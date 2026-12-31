use eventsource_stream::Eventsource;
use futures::{stream, TryStreamExt};

#[tokio::test]
async fn sse_skips_only_the_leading_utf8_bom_across_chunk_boundaries() {
    let response = "\u{feff}data: first\n\ndata: \u{feff}second\n\n".as_bytes();
    for split in 0..=response.len() {
        let chunks = [&response[..split], &response[split..]];
        let data = stream::iter(chunks.map(Ok::<_, ()>))
            .eventsource()
            .map_ok(|event| event.data)
            .try_collect::<Vec<_>>()
            .await
            .unwrap();
        assert_eq!(data, ["first", "\u{feff}second"], "split at {split}");
    }
}
