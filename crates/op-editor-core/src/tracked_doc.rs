//! The live document together with a record of what was edited.
//!
//! Undo capture, layout and the layer panel each need to know what changed
//! since they last looked, and on a very large page finding out by comparison
//! costs more than the edit. Every mutable access goes through this type, so
//! the borrow checker guarantees the record is complete: an ordinary `&mut`
//! borrow marks the whole document as edited, while
//! [`TrackedDoc::root_mut`] narrows the mark to one top-level node.

use jian_ops_schema::node::PenNode;
use jian_ops_schema::PenDocument;
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Names one exact content. Never reused, so equal values mean equal
/// documents even across clones and across different documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocEpoch(u64);

impl DocEpoch {
    pub(crate) fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// A top-level node: its page, `None` for the page-less root list, and index.
pub type RootSlot = (Option<usize>, usize);

/// Readers catch up at least once per frame; older edits need no detail.
const MAX_EDITS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageKey(DocEpoch);

impl PageKey {
    fn new() -> Self {
        Self(DocEpoch::next())
    }
}

#[derive(Debug, Default)]
struct PageKeys {
    implicit: Option<PageKey>,
    explicit: HashMap<String, PageKey>,
}

#[derive(Debug, Clone)]
pub struct TrackedDoc {
    doc: PenDocument,
    pub(crate) promoted_root_id: Option<String>,
    page_keys: Arc<PageKeys>,
    epoch: DocEpoch,
    /// The latest edits confined to one root, each with the epoch before it.
    edits: Vec<(DocEpoch, RootSlot)>,
}

impl TrackedDoc {
    pub fn page_key(&self, index: usize) -> Option<PageKey> {
        match self.doc.pages.as_deref() {
            None | Some([]) => self.page_keys.implicit.filter(|_| index == 0),
            Some(pages) => self.page_keys.explicit.get(&pages.get(index)?.id).copied(),
        }
    }

    pub(crate) fn page_index(&self, key: PageKey) -> Option<usize> {
        match self.doc.pages.as_deref() {
            None | Some([]) => (self.page_keys.implicit == Some(key)).then_some(0),
            Some(pages) => pages
                .iter()
                .position(|page| self.page_keys.explicit.get(&page.id) == Some(&key)),
        }
    }

    pub(crate) fn sync_page_keys(&mut self) {
        self.reconcile_page_keys(None);
    }

    fn reconcile_page_keys(&mut self, previous_root: Option<&str>) {
        let keys = &self.page_keys;
        let pages = self.doc.pages.as_deref().unwrap_or_default();
        if pages.is_empty() {
            if keys.implicit.is_none() {
                let original = previous_root.and_then(|id| keys.explicit.get(id)).copied();
                self.page_keys = Arc::new(PageKeys {
                    implicit: Some(original.unwrap_or_else(PageKey::new)),
                    explicit: HashMap::new(),
                });
            }
            return;
        }
        if pages.len() == keys.explicit.len()
            && pages
                .iter()
                .all(|page| keys.explicit.contains_key(&page.id))
        {
            return;
        }
        let explicit = pages
            .iter()
            .map(|page| {
                let kept = keys.explicit.get(&page.id).copied().or_else(|| {
                    keys.implicit
                        .filter(|_| self.promoted_root_id.as_ref() == Some(&page.id))
                });
                (page.id.clone(), kept.unwrap_or_else(PageKey::new))
            })
            .collect();
        self.page_keys = Arc::new(PageKeys {
            implicit: None,
            explicit,
        });
    }

    pub fn epoch(&self) -> DocEpoch {
        self.epoch
    }

    /// Mutable access to one top-level node.
    pub fn root_mut(&mut self, slot: RootSlot) -> Option<&mut PenNode> {
        let (page, index) = slot;
        let roots = match page {
            None => &mut self.doc.children,
            Some(page) => &mut self.doc.pages.as_mut()?.get_mut(page)?.children,
        };
        let root = roots.get_mut(index)?;
        if self.edits.len() == MAX_EDITS {
            self.edits.remove(0);
        }
        self.edits.push((self.epoch, slot));
        self.epoch = DocEpoch::next();
        Some(root)
    }

    /// The top-level nodes that may differ from the content at `epoch`, or
    /// `None` when that is unknown. Everything else is identical: the other
    /// nodes, their order, and all document fields.
    pub fn roots_edited_since(&self, epoch: DocEpoch) -> Option<Vec<RootSlot>> {
        if epoch == self.epoch {
            return Some(Vec::new());
        }
        let first = self.edits.iter().position(|(before, _)| *before == epoch)?;
        let mut slots: Vec<_> = self.edits[first..].iter().map(|(_, slot)| *slot).collect();
        slots.sort_unstable();
        slots.dedup();
        Some(slots)
    }

    /// Install `doc`, known to equal the content that was named `epoch`.
    pub(crate) fn restore(
        &mut self,
        doc: PenDocument,
        epoch: DocEpoch,
        promoted_root_id: Option<String>,
    ) {
        self.doc = doc;
        self.epoch = epoch;
        self.edits.clear();
        let previous_root = std::mem::replace(&mut self.promoted_root_id, promoted_root_id);
        self.reconcile_page_keys(previous_root.as_deref());
    }

    pub fn into_inner(self) -> PenDocument {
        self.doc
    }
}

impl From<PenDocument> for TrackedDoc {
    fn from(doc: PenDocument) -> Self {
        let mut tracked = Self {
            doc,
            promoted_root_id: None,
            page_keys: Arc::default(),
            epoch: DocEpoch::next(),
            edits: Vec::new(),
        };
        tracked.sync_page_keys();
        tracked
    }
}

impl Deref for TrackedDoc {
    type Target = PenDocument;
    fn deref(&self) -> &PenDocument {
        &self.doc
    }
}

impl DerefMut for TrackedDoc {
    fn deref_mut(&mut self) -> &mut PenDocument {
        self.epoch = DocEpoch::next();
        self.edits.clear();
        &mut self.doc
    }
}

impl PartialEq for TrackedDoc {
    fn eq(&self, other: &Self) -> bool {
        self.epoch == other.epoch || self.doc == other.doc
    }
}

impl PartialEq<PenDocument> for TrackedDoc {
    fn eq(&self, other: &PenDocument) -> bool {
        self.doc == *other
    }
}

impl PartialEq<TrackedDoc> for PenDocument {
    fn eq(&self, other: &TrackedDoc) -> bool {
        *self == other.doc
    }
}

impl serde::Serialize for TrackedDoc {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.doc.serialize(serializer)
    }
}

impl jian_ops_schema::image_table::SaveImageOrder for TrackedDoc {
    fn visit_save_image_sources(&self, visit: &mut dyn FnMut(&jian_ops_schema::node::ImageSrc)) {
        self.doc.visit_save_image_sources(visit);
    }
}

#[cfg(test)]
#[path = "tracked_doc_tests.rs"]
mod tests;
