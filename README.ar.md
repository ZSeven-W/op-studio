<p align="center">
  <img src="./crates/op-host-desktop/assets/icon.png" alt="OP Studio" width="120" />
</p>

<h1 align="center">OP Studio</h1>

<p align="center"><a href="https://github.com/ZSeven-W/op-studio/releases/latest">تنزيل Cloudspire · 云阙</a> &nbsp;·&nbsp; <a href="#install">التثبيت</a> &nbsp;·&nbsp; <a href="#automation">CLI / MCP</a></p>

<p align="center">
  <strong>صمّم الواجهات، وابنِ نماذج أولية تفاعلية، وأنشئ مجسّمات ثلاثية الأبعاد يمكنك تعديلها جزءًا جزءًا.</strong><br />
  <sub>سطح مكتب أصلي و WebAssembly · Rust · Jian · خادم MCP مدمج</sub>
</p>

<p align="center">
  <a href="./README.md">English</a> · <a href="./README.zh.md">简体中文</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.fr.md">Français</a> · <a href="./README.es.md">Español</a> · <a href="./README.de.md">Deutsch</a> · <a href="./README.pt.md">Português</a> · <a href="./README.ru.md">Русский</a> · <a href="./README.hi.md">हिन्दी</a> · <a href="./README.tr.md">Türkçe</a> · <a href="./README.th.md">ไทย</a> · <a href="./README.vi.md">Tiếng Việt</a> · <a href="./README.id.md">Bahasa Indonesia</a> · <a href="./README.ar.md"><b>العربية</b></a>
</p>

<p align="center">
  <a href="https://github.com/ZSeven-W/op-studio/stargazers"><img src="https://img.shields.io/github/stars/ZSeven-W/op-studio?style=flat&color=cfb537" alt="Stars" /></a>
  <a href="https://github.com/ZSeven-W/op-studio/blob/main/LICENSE"><img src="https://img.shields.io/github/license/ZSeven-W/op-studio?color=64748b" alt="License" /></a>
  <a href="https://github.com/ZSeven-W/op-studio/actions/workflows/rust-check.yml"><img src="https://img.shields.io/github/actions/workflow/status/ZSeven-W/op-studio/rust-check.yml?label=CI" alt="CI" /></a>
  <a href="https://discord.gg/h9Fmyy6pVh"><img src="https://img.shields.io/badge/Discord-Join%20chat-5865F2?logo=discord&logoColor=white" alt="Discord" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/24088?utm_source=repository-badge&amp;utm_medium=badge&amp;utm_campaign=badge-repository-24088" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/24088" alt="ZSeven-W%2Fop-studio | Trendshift" width="250" height="55" /></a>
</p>

<br />

<p align="center">
  <a href="https://op.zseven.tech">
    <img src="./screenshot/op-cover.png" alt="OP Studio — One canvas. UI, Motion &amp; 3D" width="100%" />
  </a>
</p>
<p align="center"><a href="./docs/3d-stage.md">المسرح ثلاثي الأبعاد</a> · <a href="./docs/examples/native-3d.op">native-3d.op</a> · <a href="./docs/NATIVE_3D.md">MCP</a></p>

**أصبح OP Studio الاسم الجديد لـ OpenPencil.** ما زالت ملفات &lrm;`.op` الحالية لديك تُفتح. يمكن أن يضم المستند الواحد تخطيطات الواجهات، والانتقالات بين الشاشات، والشرائح، وأجزاء ثلاثية الأبعاد قابلة للتعديل. احفظ المصدر مرة واحدة، ثم اختر تصديرًا مختلفًا لكل استخدام.

[التثبيت](#install) · [جرّب مجسّمًا](#build-a-model-in-op-studio) · [اعمل مع وكيل](#ai-native-design) · [CLI و MCP](#automation) · [ضمّن المحرر](#embed) · [البناء من المصدر](#development)

## لماذا OP Studio

| ما تريد إنشاءه | ابدأ من هنا | ما يمكنك تسليمه |
| --- | --- | --- |
| واجهة انطلاقًا من رسم تخطيطي أو لقطة شاشة | أرفق المرجع بوكيل، ثم عدّل الطبقات والمكوّنات والمتغيرات | ملف &lrm;`.op`، أو أصول، أو [كود الواجهة الأمامية](#features) |
| نموذج أولي قابل للنقر | اربط زرًا بشاشة الوجهة، ثم ادخل وضع المعاينة (Preview) وتتبّع المسار | نموذج أولي يعمل أو تصدير HTML |
| أصل ثلاثي الأبعاد | افتح [الجناح الذهبي](./docs/examples/native-3d.op)، وحدّد السقف وأدره | ملف GLB فيه عقدة شبكية (mesh) باسم لكل جزء مرئي |
| رسم بأبعاد | افتح [اللوحة ذات الثقوب الأربعة](./docs/examples/linked-panel.op)، وادخل وضع [CAD](./docs/CAD_2D.md)، وغيّر عرضها | ملف PDF أو DXF بمقياس رسم، أو جزء مسطح مرتبط مع تصدير STL |
| دراسة حركة | افتح [3d-motion.op](./docs/examples/3d-motion.op) واضغط `M` لتمرير الخط الزمني | [حركة مُصيَّرة](./docs/MOTION_GRAPHICS.md) أو صورة ثابتة عند رأس التشغيل |
| عرض تقديمي | رتّب شريحة واحدة في كل شاشة وقدّمها داخل المحرر | ملف PDF أو HTML أو PowerPoint أو فيديو |
| محرر داخل منتجك | اختر [حزمة SDK للعرض أو المحرر المحمول](#embed) | عارض &lrm;`.op` مضمّن أو مساحة عمل قابلة للتعديل |

### ما يتضمنه Cloudspire

يضم [Cloudspire · 云阙](https://github.com/ZSeven-W/op-studio/releases/latest) المسرح ثلاثي الأبعاد الأصلي، والأسطح المخصصة، وعناصر التحكم في الخامات، وتصدير GLB. ما زالت بعض أسماء ملفات الإصدار تبدأ بـ `OpenPencil-`&lrm;. اختر الملف المناسب لنظام التشغيل والمعالج لديك من **ZSeven-W/op-studio**.

**على `main` منذ Cloudspire** — ابنِ من المصدر للحصول على مهارة النمذجة من الصور المرجعية، وأوامر `op 3d`، والتشطيبات متعددة الطبقات، والتحريك الهيكلي، وأداة Pat، والبحث عبر الصفحات، والمحرر المحمول. تُميَّز هذه الإضافات صراحةً في الأمثلة أدناه.

<a id="install"></a>

## التثبيت

**على macOS (Homebrew):**

```bash
brew install --cask op-studio
```

يثبّت [حزمة cask الرسمية](https://formulae.brew.sh/cask/op-studio) تطبيق سطح المكتب. شغّل واجهة سطر الأوامر المرفقة مباشرة كي يبقى الأمر `op` متاحًا لـ 1Password.

```bash
"/Applications/OP Studio.app/Contents/MacOS/op" --version
```

**على Windows (Scoop):**

```powershell
scoop bucket add op-studio https://github.com/zseven-w/scoop-op-studio
scoop install op-studio/op-studio
```

**التنزيل المباشر لنظامي Linux و Windows:** [GitHub Releases](https://github.com/ZSeven-W/op-studio/releases/latest) — ملف &lrm;`.exe` (لنظام Windows)، وملفات &lrm;`.AppImage` / &lrm;`.deb` / &lrm;`.rpm` (لنظام Linux)

يتحقق مثبّت Windows بصيغة &lrm;`.exe`، وحزمتا Scoop كلتاهما، ومثبّت واجهة سطر الأوامر `install-op.ps1`&lrm;
من بيئة التشغيل Visual C++ v14 ذات الإصدار المحدد والموقّعة من Microsoft، وتتولى صيانتها عند الحاجة،
وذلك عند كل تثبيت أو ترقية. أما أرشيفات &lrm;`.zip` المحمولة لنظام Windows وحزم VSIX لنظام Windows
فلا تشغّل مثبّت نظام بصلاحيات مرتفعة؛ ثبّت
[أحدث حزمة Visual C++ Redistributable مدعومة](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170)
من Microsoft قبل استخدام هذه الملفات مباشرة.

> إذا حذّر Windows من ملف نزّلته، فـ[تحقق من المثبّت](./docs/security/antivirus-false-positives.md) قبل تشغيله.

<details>
<summary>تثبيت واجهة سطر الأوامر المستقلة</summary>

تأتي حزمة `op` المستقلة (formula) من مستودع المشروع (tap). إذا كنت تستخدم واجهة سطر أوامر 1Password بالفعل، فاستخدم الملف التنفيذي المرفق أعلاه لتفادي تعارض الأسماء.

```bash
brew tap zseven-w/op-studio
brew trust --tap zseven-w/op-studio
brew install zseven-w/op-studio/op
```

أو استخدم النص البرمجي للتثبيت (macOS / Linux):

```bash
curl -fsSL https://raw.githubusercontent.com/ZSeven-W/op-studio/main/scripts/install-op.sh | bash
```

في Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/ZSeven-W/op-studio/main/scripts/install-op.ps1 | iex
```

</details>

<details>
<summary>Nix · Linux x86_64</summary>

```bash
nix develop
nix run .                         # launch the desktop app
nix build .#op-studio            # native web host + wgpu web bundle
nix build .#op-cli                # the `op` CLI
nix build .#prebuilt              # use the matching upstream desktop archive
nix build .#prebuilt-cli          # use the matching upstream CLI archive
nix build .#web-server            # native GL-free web server + web bundle
nix build .#runtime-prebuilt      # prebuilt desktop + `op` CLI runtime
nix build .#web-sdk-packages      # npm tarballs for the web SDKs
nix build .#appimage              # portable desktop AppImage
```

يستخدم ملف flake سلسلة أدوات Rust ذات الإصدار المحدد في `rust-toolchain.toml`، وهو
منشور حاليًا لـ `x86_64-linux`. لا يُنتج ملف flake حزمة Debian
حتى الآن؛ استخدم ملفات الإصدار الرسمية عند الحاجة إلى ملف &lrm;`.deb`.
تستخدم مخرجات `prebuilt` رقم الإصدار والبصمات (hashes) المحددة في
`nix/release-manifest.json`، بمعزل عن إصدار مصدر مساحة العمل.
بعد نشر إصدار، يفتح سير عمل الإصدار طلب سحب (PR) لتحديث ذلك
البيان. وإلى أن يُدمج، تواصل مخرجات prebuilt استخدام الإصدار المنشور السابق؛
أما المخرجات المبنية من المصدر فتبني دائمًا المصدر المسحوب حاليًا (checked-out).

</details>

<a id="build-a-model-in-op-studio"></a>

## بناء مجسّم في OP Studio

<p align="center">
  <a href="./docs/3d-stage.md">
    <img src="./screenshot/stage.png" alt="OP Studio · 3D Stage" width="100%" />
  </a>
</p>

جرّب تعديلًا واحدًا قبل أن تبدأ مشهدًا جديدًا.

1. نزّل [native-3d.op](./docs/examples/native-3d.op) باستخدام **Download raw file** على GitHub. افتحه في OP Studio وادخل المسرح ثلاثي الأبعاد. للحصول على مجسّم فارغ، انقر المكعب في شريط الأدوات.
2. في **Layers**، وسّع `金顶小亭` ثم `屋顶` وحدّد `金顶`. اسحب الحلقة الخضراء للمحور Y باستخدام **Rotate**. اسحب في المساحة الفارغة لتدوير الكاميرا حول المجسّم. تبقى القاعدة والجدران في مكانها.
3. أخفِ السقف لفحص البنية، ثم أظهره من جديد. اقفل الأجزاء المنتهية، وعدّل الخشونة (roughness)، وحرّك الضوء للتحقق من الانعكاسات.
4. احفظ مصدر &lrm;`.op`. اختر **Export GLB** لاستخدامه في مشهد آخر. يحتفظ كل جزء مرئي باسمه وتحويله وخامته. تستطيع الأداة المستقبِلة تحديد السقف بمعزل عن غيره. تبقى شبكة التحرير ومقابض المحاور ودوران الكاميرا داخل OP Studio.

[عناصر التحكم في المسرح](./docs/3d-stage.md) · [تفاصيل الهندسة والوحدات والتصدير](./docs/NATIVE_3D.md) · [Jian، إطار العمل الذي نستخدمه للعرض الرسومي بلغة Rust](https://github.com/ZSeven-W/jian)

### تحريك مفصلة (`main`)

افتح [swing.op](./docs/examples/swing.op) وادخل المسرح. يدور الذراع البرتقالي حول أعلى الحامل الأزرق في حلقة مدتها ثانيتان.

1. انقر في منتصف الخط الزمني لإيقاف التشغيل مؤقتًا قرب أعلى نقطة. فعّل **Bones** وحدّد `Hinge`.
2. اختر **Z** وانقر **+5°** لكتابة مفتاح دوران (rotation key). اضغط **Play** لترى الذراع يتأرجح أعلى بينما يبقى الحامل ثابتًا.
3. استخدم **Edit binding** لمعاينة كيف يتبع جزء ما مفصلًا. طبّق التغيير أو ألغِ المعاينة. احفظ ملف &lrm;`.op` وصدّر GLB للاحتفاظ بالمفاصل وأوزان الجلد (skin weights) ومقطع التحريك.

[ابنِ الهيكل نفسه باستخدام CLI](./docs/NATIVE_3D.md#native-skeletal-animation)

### النمذجة من صور مرجعية باستخدام GPT (`main`)

أرفق مناظر أمامية وجانبية وخلفية متسقة بوكيل يدعم الرؤية. أعطه مرجعًا للمقياس وسمِّ الأجزاء التي تريد تعديلها لاحقًا. المنظر الواحد يترك العمق والأسطح المخفية للتخمين.

> استخدم المناظر المرفقة لنمذجة مصباح مكتبي في OP Studio. سمِّ الأجزاء: القاعدة والذراع والمفصلة والغطاء. طابق الصورة الظلية الأمامية أولًا. حدّد عمق الغطاء من المنظر الجانبي وأبقِ المفصلة منفصلة. استخدم Satin للغطاء و Iron للمفصلة. صيّر صورتين للفحص من الأمام والجانب، واذكر أي فروق، وعدّل الأجزاء المتأثرة فقط. احتفظ بالمصدر القابل للتعديل وصدّر GLB.

تقود [مهارة image-to-3d](./crates/op-ai-skills/skills/knowledge/image-to-3d.md) المدمجة الوكيل من القياسات إلى هندسة قابلة للتعديل. استخدم الوصل بين المقاطع (loft) للمقاطع العرضية المتغيرة، والسحب على مسار (sweep) للزخارف المنحنية، والنقش البارز (relief) لتفاصيل السطح. على `main`، اختر من بين 12 تشطيبًا منها الحجر والذهب والخشب والطلاء الزجاجي والحرير والفراء واللؤلؤ. اضبط الطبقة الشفافة (clearcoat) واللمعان (sheen) وعدم التماثل الاتجاهي (anisotropy) ومقياس النسيج (texture scale) والزخرفة المفرغة (openwork). جرّب **Pat** لمعاينة تشوّه موضعي. يبقى هذا التفاعل داخل المحرر.

<a id="ai-native-design"></a>

## التصميم المبني على الذكاء الاصطناعي

اختر مزوّدًا في **Agent Settings**. يمكن لتطبيق سطح المكتب أيضًا الاتصال بعملاء محليين مثل Claude Code و Codex و OpenCode و Copilot. يستخدم محرر المتصفح مزوّدي API المدمجين. لأول مهمة واجهة، جرّب هذا الموجّه (prompt) على صفحة جديدة.

> صمّم لوحة معلومات للطلبات مخصصة لسطح المكتب، فيها شريط تصفية وجدول قابل للفرز ودرج للتفاصيل. أنشئ شارات حالة قابلة لإعادة الاستخدام ومتغيرات ألوان مشتركة. اربط صفًا بشاشة التفاصيل. أبقِ التسميات قابلة للتعديل وأرني أسماء الطبقات.

حدّد نتيجة واحدة واطلب تعديلًا محددًا، مثل «اجعل الدرج المحدد أضيق وأبقِ الجدول ثابتًا». في المشاريع الأكبر، يمكن لفرق الوكلاء تقسيم الصفحة إلى أقسام. استخدم دليل الأسلوب وطقم مكوّنات مشتركًا للحفاظ على اتساق النتائج.

<a id="automation"></a>

## واجهة سطر الأوامر — `op`

تتحكم واجهة سطر الأوامر في OP Studio عبر HTTP MCP. استخدم `op start` للتحكم في سطح الرسم (canvas) على سطح المكتب، و `op start --web` لمحرر المتصفح، و `op start --headless --file study.op` لملف محلي. تحقق من `op status` قبل الكتابة. [أوامر CLI وخياراتها](./crates/op-cli/src/usage.txt)

### إنشاء قلادة وفحصها وتعديلها وتصديرها (`main`)

من جذر [نسخة مصدرية](#development) على macOS أو Linux، ابنِ واجهة سطر الأوامر ومضيف سطح المكتب معًا. يستخدم هذا المثال منفذًا محليًا مخصصًا وملفًا جديدًا. اختر منفذًا واسم ملف غير مستخدمين. تستدعي دالة الصدفة (shell) النسخة المبنية محليًا مباشرة، فيبقى أي أمر `op` موجود يعمل.

```sh
cargo build --locked -p op-cli -p op-host-desktop
studio_cli() {
  OPENPENCIL_DESKTOP_BIN="$PWD/target/debug/openpencil-desktop" ./target/debug/op --port 43121 "$@"
}
studio_cli start --headless --file study.op
studio_cli status
studio_cli tools
studio_cli 3d create @docs/examples/pendant.json
```

استخدم قيمة `nodeId` المُعادة بدلًا من `n1` أدناه. تمنح [وصفة القلادة](./docs/examples/pendant.json) اللؤلؤة والحلقة معرّفَي جزء منفصلين. يغيّر هذا التعديل تشطيب اللؤلؤة وزاوية الكاميرا.

```sh
NODE_ID=n1
studio_cli 3d get "$NODE_ID" --part drop
studio_cli 3d update "$NODE_ID" '{"part":{"id":"drop","clearcoat":0.65,"coat_roughness":0.18},"view":{"yaw":45,"spin":false}}'
studio_cli 3d export "$NODE_ID" --output pendant.glb
studio_cli stop
```

افتح `study.op` لمواصلة التحرير. افحص `pendant.glb` في عارض glTF وابحث عن العقدتين الشبكيتين `drop` و `loop`.

### أتمتة سير عمل ثنائي الأبعاد

- استورد ملف Figma بالأمر `op import:figma dashboard.fig --out dashboard.op`.
- عندما يكون المستند المستهدف مفتوحًا، استخدم `op design @page.json` لدفعة من التعديلات و `op design:lint` لفحص النتيجة.
- شغّل `op codegen:export --framework react-tailwind --out ./ui` لتوليد الكود المصدري من التصميم.
- استخدم `op export-deck --output slides.pptx` لتصدير لوحات العمل (boards) في الصفحة النشطة.

### ربط عميل MCP

استخدم فهرس الأدوات **الكامل** للنمذجة. لا يتضمن الفهرس المبسّط أدوات الأبعاد الثلاثة. تحقق من المستند المتصل ومن الأدوات التي يعيدها `op tools`. يدعم الملف التنفيذي لسطح المكتب أيضًا stdio عبر &lrm;`--mcp <path>`&lrm;.

| المهمة | أدوات MCP |
| --- | --- |
| تخطيط التصميم | `get_guidelines` و `get_style_guide_tags` و `get_style_guide` |
| بناء صفحة على مراحل | `design_skeleton` و `design_content` و `design_refine` |
| إنشاء مجسّم أو تعديله | `create_3d_scene` و `get_3d_scene` و `update_3d_scene` |
| تصدير عنصر واحد أو دفعة | `export_item` و `export_nodes` |

على `main`، اطلب `get_guidelines` مع &lrm;`{"topic":"image-to-3d"}`&lrm; أو شغّل &lrm;`./target/debug/op skill:export image-to-3d --out ./skills` للحصول على نسخة محلية. تأخذ أدوات النمذجة هندسة منظَّمة. [أمثلة MCP](./docs/NATIVE_3D.md#from-references-to-a-native-model) · [مهارة الوكيل](https://github.com/ZSeven-W/openpencil-skill)

<a id="features"></a>

## الميزات

| سير العمل | ما يمكنك تعديله أو تصديره |
| --- | --- |
| الرسم والتخطيط | ارسم المتجهات بأدوات القلم والعمليات المنطقية (boolean). استخدم الإطارات والقيود وخطوط المحاذاة والانجذاب (snapping) والتخطيط التلقائي والصفحات المتعددة. استورد الصور وملفات SVG وأيقونات Iconify. |
| التنقل | على `main`، استخدم **Cmd/Ctrl + click** لتحديد طبقة متداخلة. يبحث **Cmd/Ctrl + F** في أسماء الصفحات ولوحات العمل وأسماء الطبقات والنصوص عبر المستند. استخدم **Return to origin** لاستعادة عرضك السابق. |
| أنظمة التصميم | اربط الألوان والأرقام والسلاسل النصية بمتغيرات، وبدّل محاور السمات، وتجاوز خصائص مثيلات المكوّنات. أعد استخدام أطقم الواجهات وصدّر خصائص CSS المخصصة. |
| الاستيراد والالتقاط | استورد ملفات Figma &lrm;`.fig` أو HTML أو لقطات المتصفح. ابدأ من قالب، أو استورد دليل أسلوب DESIGN.md، أو استخدم [إضافة Chrome للالتقاط](./packages/op-chrome-extension/README.md). |
| النماذج الأولية | ارسم وصلات الشاشات وعدّلها، وسمِّ المسارات، وافحص النقاط التفاعلية (hotspots) في المعاينة. على `main`، يدعم HTML المتحرك المصدَّر ساعة إطارات حتمية لالتقاطات قابلة للتكرار. |
| النمذجة ثلاثية الأبعاد | اجمع ستة أنواع من المجسمات الصلبة وأسطحًا مخصصة. جمّع الأجزاء وسمِّها وأخفها واقفلها. عدّل التحويلات والنقش البارز على السطح والخامات والإضاءة وإعدادات الكاميرا. صدّر الأجزاء المرئية إلى GLB. |
| الحركة والصوت | مرّر المقاطع على الخط الزمني. صيّر MP4 أو GIF أو APNG أو تسلسلات PNG، أو صدّر الحركة المدعومة بصيغة Lottie. راجع [سير عمل الصوت](./crates/op-audio/README.md) لاستيراد الصوت ومزجه وتوليده. |
| العروض التقديمية | ابدأ من قالب شرائح، وراجع ترتيب الشرائح في الشريط الجانبي، وقدّم داخل المحرر. صدّر PDF أو HTML مستقلًا أو PPTX قابلًا للتعديل أو فيديو. |
| الأصول والكود | صدّر PNG و JPEG و WebP و SVG و PDF. ولّد React + Tailwind أو HTML + CSS أو Vue أو Svelte أو Flutter أو SwiftUI أو Jetpack Compose أو React Native. راجع [خيارات تصدير CLI](./crates/op-cli/src/usage.txt). |
| التحرير الجماعي | اربط الأقران (peers)، وشاهد مؤشرات المتعاونين عن بُعد، وراجع كل تعارض على حدة. تصف [حدود التعاون](./docs/security/p2p-collaboration-threat-model.md) جلسات الشبكة المحلية والقبول وسلوك المرحِّل (relay). |
| Git | استنسخ مستودعًا، وبدّل الفروع، واسحب وادفع من المحرر. يتضمن وضع المجلد دمجًا ثلاثي الاتجاهات وحلًّا للتعارضات لكل عقدة على حدة. |

<a id="embed"></a>

### اختر طريقة التكامل

| الحاجة | الحزمة أو الدليل |
| --- | --- |
| عرض تصميم للقراءة فقط في موقع ويب | [عارض JavaScript](./packages/op-studio-web-sdk/README.md) · [React](./packages/op-studio-web-sdk-react/README.md) · [Vue](./packages/op-studio-web-sdk-vue/README.md) |
| تعديل المستندات داخل تطبيق مضيف | [المحرر المحمول على `main`](./packages/op-embedded-canvas/README.md) لصفحات HTML المستقلة و Qwen Work و WorkBuddy. افتح الملفات المحلية واحفظها صراحةً. |
| العمل داخل بيئة تطوير أو وكيل | [VS Code](./packages/op-vscode/README.md) · [Codex](./packages/op-codex/README.md) · [DeepSeek Harness](./packages/op-dsh/README.md) · [Qoder](./packages/op-qoder/README.md) · [Doubao](./packages/op-doubao/README.md) |
| تشغيل محرر متصفح كامل | [شغّل مضيف الويب](#development) محليًا أو استخدم [صورة Docker](#docker). يستخدم محرر المتصفح مزوّدين مدمجين. تعمل تكاملات وكلاء CLI و ACP المحليين على سطح المكتب. |

### المستندات الكبيرة والتفاعل ثلاثي الأبعاد على `main`

يحتفظ المحرر الأصلي بلوحات العمل التي لم تتغير أثناء سحب طبقة، ويعيد استخدام بكسلات الحواف أثناء التكبير والتصغير، ويرسم إطارًا نهائيًا حادًّا عند انتهاء الإيماءة. يؤدي تحريك مجسّم في المسرح ثلاثي الأبعاد إلى تحديث الوضعية الحية ولوحة الفحص (inspector) معًا. وعند ترك المؤشر تُكتب الوضعية في المستند كخطوة تراجع واحدة. وفي المجسّم المستقل، يستطيع المحرر تحديث بياناته ثلاثية الأبعاد دون إعادة تخطيط لوحات العمل الأخرى.

للقياس على عتادك، شغّل [مسبار سطح الرسم الكثيف](./crates/op-host-native/tests/large_doc_frame_probe.rs) أو [مسبار الدوران ثلاثي الأبعاد](./crates/op-host-native/tests/model3d_frame_probe.rs). يستخدم كلاهما مصيّر wgpu الأصلي ويتضمن قراءة البكسلات. يولّد مسبار سطح الرسم 100 لوحة عمل تضم 10100 عقدة في المجموع. ويحتاج المسبار ثلاثي الأبعاد إلى مجسّم &lrm;`.op` قابل للتعديل فيه جزء مرئي غير مقفل.

```sh
cargo test --release -p op-host-native --features desktop-host --test large_doc_frame_probe dense_board_ -- --ignored --nocapture --test-threads=1
OP_PERF_3D=docs/examples/native-3d.op cargo test --release -p op-host-native --features desktop-host --test model3d_frame_probe -- --ignored --nocapture
```

## اختصارات لوحة المفاتيح

على `main`، استخدم **Cmd+F** على macOS أو **Ctrl+F** على Windows و Linux للبحث عن النصوص والصفحات ولوحات العمل والطبقات في هذا الملف. اكتب للتصفية، واستخدم ↑ أو ↓ لاختيار نتيجة، واضغط Enter للانتقال إليها. يُبقي Esc الموضع الجديد. تستعيد **Return to origin** الصفحة والتحديد ومنطقة العرض السابقة.

| المفتاح     | الإجراء           |     | المفتاح       | الإجراء                   |
| ----------- | ----------------- | --- | ------------- | ------------------------- |
| `M`         | الخط الزمني للحركة |     | `Esc`         | الخروج من المسرح ثلاثي الأبعاد |
| `V`         | تحديد             |     | `Cmd+S`       | حفظ                       |
| `R`         | مستطيل            |     | `Cmd+Z`       | تراجع                     |
| `O`         | قطع ناقص          |     | `Cmd+Shift+Z` | إعادة                     |
| `L`         | خط                |     | `Cmd+C/X/V/D` | نسخ/قص/لصق/تكرار          |
| `T`         | نص                |     | `Cmd+G`       | تجميع                     |
| `F`         | إطار              |     | `Cmd+Shift+G` | فك التجميع                |
| `P`         | أداة القلم        |     | `Cmd+Shift+P` | تصدير (PNG/JPG/WEBP/PDF)  |
| `H`         | اليد (تحريك)      |     | `Cmd+Shift+C` | لوحة الكود              |
| `Del`       | حذف               |     | `Cmd+Shift+V` | لوحة المتغيرات            |
| `[ / ]`     | إعادة الترتيب     |     | `Cmd+J`       | دردشة الذكاء الاصطناعي    |
| Arrows      | إزاحة 1px         |     | `Cmd+,`&lrm;       | إعدادات الوكيل            |
| `Cmd+Alt+U` | اتحاد منطقي       |     | `Cmd+Alt+S`   | طرح منطقي                 |
| `Cmd+Alt+I` | تقاطع منطقي       |     | `Cmd+Shift+S` | حفظ باسم                  |

<a id="development"></a>

## الاستنساخ (مع الوحدات الفرعية)

لمعرفة متطلبات Windows المسبقة، راجع [دليل البناء على Windows](./docs/build_windows/BUILD_WINDOWS.md).

```bash
git clone --recurse-submodules https://github.com/ZSeven-W/op-studio.git
cd op-studio
# Or already cloned — sync first so stale submodule URLs pick up .gitmodules changes:
git submodule sync --recursive && git submodule update --init --recursive
```

توجد ثلاث وحدات فرعية (submodules) تحت `vendor/`&lrm;، وكلها عامة وتُجلب عبر HTTPS (دون حاجة إلى مفتاح SSH): `jian` (إطار واجهات wgpu — العناصر الرسومية والعرض والأحداث)، و `casement` (نسخة متفرعة من winit)، و `agent` (`agent-rs` — بيئة تشغيل وكلاء بلغة Rust مشتركة بين المنتجات، يستخدمها OP و Zode). أما `vendor/anthropic-agent-sdk` فهو مُتتبَّع داخل الشجرة نفسها وليس وحدة فرعية.

## البدء السريع (التطوير)

```bash
# Web dev server (builds the wgpu wasm bundle, then runs the headless web host)
bash scripts/start-web-rust.sh
```

تُحفظ بيانات اعتماد المزوّدين المدمجين وتوليد الصور و Openverse التي تُدخل في المتصفح
في `localStorage` ضمن الأصل نفسه (same-origin)
(`openpencil-rust-web-credentials`) افتراضيًا،
منفصلة عن تفضيلات الويب العادية. تُرسل بيانات الاعتماد التي يحتاجها طلب ذكاء اصطناعي
مع ذلك الطلب، لكن الخادم الخلفي (daemon) لا يكتب لقطة المتصفح في
`settings.json`.

يمكن للنشر الخاص أن يفعّل حفظ البيانات على الخادم عبر
`OPENPENCIL_PERSIST_WEB_CREDENTIALS_SERVER=true`. يسري هذا الإعداد
على النشر كله؛ وتستبدل كل لقطة مقبولة من المتصفح النسخة المشتركة
التي يملكها المتصفح. فعّله فقط لنشر موثوق ومقيّد الوصول
فيه ملف مسؤول نشط واحد، وخلف HTTPS. يؤدي إيقاف الإعداد إلى
إزالة بيانات الاعتماد التي يملكها المتصفح والمحفوظة سابقًا عند التشغيل التالي،
مع الإبقاء على الإعدادات التي يملكها المشغّل. وكما هو الحال مع كل `localStorage`،
يمكن للنصوص البرمجية من الأصل نفسه قراءة هذه القيم، لذا يجب حماية أصل الويب
من النصوص البرمجية غير الموثوقة و XSS. قبل الرجوع إلى إصدار سابق لهذا
الإعداد، أوقفه وشغّل الإصدار الحالي مرة واحدة لمسح
النسخة التي يملكها المتصفح.

يدعم مضيف الويب وكلاء مفاتيح API المدمجين فقط. يبقى وكلاء CLI و ACP
على النسخة الأصلية فقط: فلا يظهرون في منتقي النماذج على الويب، ولا يُخزَّنون في لقطات
بيانات اعتماد المتصفح، ولا يُزامَنون مع الخادم، ولا يُتاحون عبر
مسارات الاتصال على الويب. لا يجيب خادم الويب المحلي (daemon) عن طلبات المتصفح إلا من أصله
هو على مضيف loopback أو عنوان IP، وتشترط نقاط نهاية بيانات الاعتماد والذكاء الاصطناعي
إضافةً إلى ذلك أصلًا من loopback/localhost افتراضيًا. يجب على بروكسي عكسي (reverse proxy)
عام أن يضبط `OPENPENCIL_WEB_ALLOWED_ORIGINS` على قائمة مفصولة بفواصل من
الأصول الدقيقة، مثل `https://studio.example.com`.

لا يتيح حفظ البيانات على الخادم للطلبات التي يتحكم فيها المتصفح الوصول إلى نقاط نهاية
المزوّدين من نوع loopback أو الخاصة أو link-local أو البيانات الوصفية (metadata) أو المحجوزة. أما النشر
الخاص الموثوق الذي يستخدم عمدًا مزوّدًا داخليًا فعليه أن يضبط بشكل منفصل
`OPENPENCIL_WEB_AI_ENDPOINT_ALLOWLIST` على قائمة مفصولة بفواصل من أصول عناوين URL
الدقيقة، مثل `http://127.0.0.1:11434,https://llm.internal.example`.

أو شغّله كتطبيق سطح مكتب:

```bash
cargo run --locked -p op-host-desktop --bin openpencil-desktop
```

> استخدم [سلسلة أدوات Rust ذات الإصدار المحدد](./rust-toolchain.toml). تسرد حزم SDK والإضافات اعتماديات بناء JavaScript الخاصة بها في أدلة حزمها.

<a id="docker"></a>

### Docker

تنشر إصدارات Rust الموسومة صورة واحدة لمضيف الويب. لم تعد صور TypeScript المتقاعدة، التي كانت تضم أدوات CLI للذكاء الاصطناعي، تُنشر.

| الصورة | المحتويات |
| --- | --- |
| `ghcr.io/zseven-w/op-studio-web:vX.Y.Z` | مضيف ويب Rust، وحزمة wasm، وأصول wgpu (`linux/amd64`&lrm; و `linux/arm64`&lrm;) |

تعرض واجهة الويب ملفات تعريف الوكلاء المدمجة فقط؛ ولا تُضمَّن أدوات Claude/Codex/OpenCode/Copilot CLI في صور Docker.

**التشغيل:**

```bash
VERSION="$(scripts/workspace-version.sh)"
docker run -d -p 127.0.0.1:3100:3100 "ghcr.io/zseven-w/op-studio-web:v${VERSION}"
```

ثم افتح `http://localhost:3100/`&lrm;.

**استخدامه من جهاز آخر (LAN / Tailscale):**

انشر المنفذ على العنوان الخاص للمضيف بدلًا من ذلك، ثم افتح `http://<private-ip>:3100/`&lrm; على الجهاز الآخر. يمكن للوكلاء استخدام المستند نفسه على `http://<private-ip>:3100/mcp`.

```bash
docker run -d -p <private-ip>:3100:3100 "ghcr.io/zseven-w/op-studio-web:v${VERSION}"
```

إذا أبلغ Docker عن `cannot assign requested address` (لا يستطيع OrbStack على macOS الربط بعنوان IP الخاص بجهاز Mac نفسه)، فاستخدم &lrm;`-p 3100:3100`&lrm; الذي يستمع على كل واجهات الشبكة.

لا يوجد تسجيل دخول في هذا الوضع: يستطيع كل من يصل إلى المنفذ قراءة المستند وتعديله، فأبقِه على شبكة تثق بها. ولفتحه باسم المضيف (مثل اسم Tailscale MagicDNS) بدلًا من عنوان IP، أضف &lrm;`-e OPENPENCIL_WEB_ALLOWED_ORIGINS=http://<host-name>:3100`&lrm;.

**البناء محليًا:**

```bash
docker build -f Dockerfile.web-rust -t op-studio-web .
docker run -p 127.0.0.1:3100:3100 op-studio-web
```

## التقنيات المستخدمة

|                 |                                                                                            |
| --------------- | ------------------------------------------------------------------------------------------ |
| **النواة**       | مساحة عمل Rust (`crates/`&lrm;) — حالة المحرر، والعناصر الرسومية، والمضيفات، و MCP، والذكاء الاصطناعي، وتوليد الكود                 |
| **العرض الرسومي**   | Jian · wgpu (Rust / WebAssembly) |
| **إطار الواجهات** | إطار jian لواجهات wgpu، مكتوب بلغة Rust الخالصة ومضمّن في المستودع (vendored): العناصر الرسومية والتخطيط والأحداث والتحديث الفوري (`vendor/jian`) |
| **النوافذ**      | نسخة `casement` المتفرعة المدمجة من winit                                                            |
| **سطح المكتب**   | الملف التنفيذي الأصلي `openpencil-desktop` — دون محرك متصفح                                      |
| **حزمة SDK للويب** | عارض &lrm;`.op` للقراءة فقط (TypeScript) في &lrm;`@zseven-w/op-studio-web-sdk` مع محوّلَي React 19 / Vue 3              |
| **CLI**         | الأمر `op` — تحكم عبر الطرفية، ولغة DSL للتصميم على دفعات                                                   |
| **الذكاء الاصطناعي**         | بيئة تشغيل وكلاء مدمجة بلغة Rust · Anthropic SDK · Claude Agent SDK · OpenCode SDK · Copilot SDK |
| **فحص الكود**        | clippy · rustfmt (Rust) · oxlint · oxfmt (SDK الويب)                                          |
| **تنسيق الملف** | ملفات &lrm;`.op` — قائمة على JSON ومقروءة للبشر وملائمة لـ Git                                            |

## المنظومة

يُعد OP Studio جزءًا من عائلة أدوات مكتوبة بلغة Rust الخالصة ومبنية على الذكاء الاصطناعي من **[ZSeven-W](https://github.com/ZSeven-W)**. وهي تتكامل معًا: يعرض `jian` واجهة OP Studio، ويشغّل `agent-rs` وكلاءه، ويتذكّر `noema`، ويصمّم `zode` من الطرفية.

| المشروع | ما هو |
| ------- | ---------- |
| <img src="./screenshot/logo-dsh-openpencil.png" alt="DSH OP Studio" width="40" /> **[DSH OP Studio](./packages/op-dsh)** | إضافة DeepSeek Harness لـ OP Studio — معاينات &lrm;`.op` دقيقة متعددة الإطارات، وسطح رسم تفاعلي، ومحرر مُدار بأدوات تصميم أصيلة للوكلاء، داخل المحادثة مباشرة. |
| **[Codex OP Studio](./packages/op-codex)** | إضافة Codex لـ OP Studio — سطح رسم تفاعلي بـ Rust/WASM لتصميم الواجهات بمساعدة الذكاء الاصطناعي، مع إعداد بموجّه واحد، وتحسين التحديد، ودورة كاملة من فتح ملفات &lrm;`.op` وحفظها. |
| <img src="./screenshot/logo-zode.png" alt="Zode logo" width="40" /> **[Zode](https://github.com/ZSeven-W/zode)** | مساعد برمجة مفتوح المصدر ومبني على الذكاء الاصطناعي لطرفيتك — واجهة طرفية نصية (TUI) سريعة بلغة Rust (`ratatui`) تقرأ الكود لديك وتشغّل الأوامر وتبحث في الملفات وتدير git. يقود OP Studio عبر MCP. |
| **[agent-rs](https://github.com/ZSeven-W/agent-rs)** | بيئة تشغيل غير متزامنة بلغة Rust الخالصة لإطلاق وكلاء النماذج اللغوية الكبيرة — متعددة المزوّدين، وتدعم الأدوات من البداية إلى النهاية، بأذونات منظَّمة، و MCP حقيقي، ودون أي `unsafe`. تشغّل بيئة الوكلاء المدمجة في OP Studio (`vendor/agent`) و Zode. |
| <img src="./screenshot/logo-jian-rounded.png" alt="jian logo" width="40" /> **[jian](https://github.com/ZSeven-W/jian)** | إطار واجهات wgpu بلغة Rust الخالصة — العناصر الرسومية والتخطيط والأحداث والتحديث الفوري في حزمة واحدة. يحوّل مستندًا تصريحيًا بتنسيق &lrm;`.op` إلى تطبيق أصلي يمكن للذكاء الاصطناعي التحكم فيه، دون بيئة تشغيل JS ودون DOM ودون Electron. هو إطار واجهات OP Studio (`vendor/jian`). |
| <img src="./screenshot/logo-noema-rounded.png" alt="noema logo" width="84" /> **[noema](https://github.com/ZSeven-W/noema)** | نظام ذاكرة محلي أولًا وغير متجهي لوكلاء البرمجة. ذاكرة دائمة في ملفات قابلة للفحص، وطابور مراجعة للمدخلات الجديدة، واستدعاء معجمي (دون تضمينات) — يعمل عبر Zode و Codex و Claude Code وبيئات تشغيل MCP. |

## بنية المشروع

يتشارك محررا سطح المكتب والمتصفح نموذج مستند واحدًا بلغة Rust. يوفّر [Jian](./vendor/jian) العناصر الرسومية والعرض على وحدة المعالجة الرسومية. وتتولى [نواة المحرر](./crates/op-editor-core) تعديلات المستند والتراجع، بينما تربطها [طبقة المضيف](./crates/op-editor-host-core) بكل منصة.

<details>
<summary>استعرض مساحة العمل</summary>

```text
op-studio/
├── crates/                   Rust workspace — the product
│   ├── op-editor-core/       Canonical `.op` (PenDocument) editor state + EditorCommand + design variables
│   ├── op-editor-ui/         Platform-free widgets + RenderBackend facade (wasm32-clean)
│   ├── op-editor-host-core/  Transport-free host state machines shared by all hosts
│   ├── op-collab/            Open collaboration wire types, canonical hashes, and exact document apply
│   ├── op-collab-transport/  Native Noise/TCP transport, bounded admission, and optional LAN discovery
│   ├── op-collab-smoke/      Two-process authenticated collaboration recovery matrix
│   ├── op-host-native/       Native host lib — winit + wgpu (desktop + mobile)
│   ├── op-engine-ffi/        Player C ABI — embed the canvas in iOS / Android shells
│   ├── op-engine-jni/        Android JNI marshalling layer for op-engine-ffi
│   ├── op-host-web/          Browser bundle — wasm32 cdylib, wgpu renderer
│   ├── op-host-desktop/      Desktop binary `openpencil-desktop`; also the `--serve-web` daemon
│   ├── op-host-services/     Headless serve-web / MCP daemon lib
│   ├── op-host-web-server/   Thin GL-free web-server binary
│   ├── op-cli/               CLI tool — `op` command
│   ├── op-mcp/               MCP server — tools, batch design, layered workflow
│   ├── op-ai/                AI providers, chat runtime, streaming
│   ├── op-ai-skills/         AI prompt skill engine (phase-driven prompt loading)
│   ├── op-orchestrator/      Concurrent agent-team orchestration
│   ├── op-codegen/           Code generators (React, HTML, Vue, Flutter, ...)
│   ├── op-figma/             Figma .fig file parser and converter
│   ├── op-git/               Git integration — clone, branch, push/pull, merge
│   └── ...                   op-opmerge / op-pen-loader / op-design-lint / op-i18n /
│                             op-config-store / op-process-io / op-acp / op-smoke / ...
├── packages/                 Web SDK & editor/agent integrations
│   ├── op-embedded-canvas/    Portable WebAssembly editor
│   ├── op-studio-web-sdk/           Read-only `.op` web viewer SDK (wraps the wasm bundle)
│   ├── op-studio-web-sdk-react/     React 19 adapter
│   ├── op-studio-web-sdk-vue/       Vue 3 adapter
│   ├── op-vscode/            VS Code extension for `.op` and `.fig` editing
│   ├── op-chrome-extension/  Chrome extension for capturing rendered web pages
│   ├── op-dsh/               DeepSeek Harness plugin (`@zseven-w/dsh-openpencil`)
│   └── op-codex/             Codex plugin (`@zseven-w/codex-openpencil`)
├── vendor/                   Vendored subsystems (git submodules)
│   ├── jian/                 wgpu UI framework — widgets/render/events
│   ├── casement/             winit fork
│   └── agent/                Cross-product Rust agent runtime (agent-rs)
└── .githooks/                Pre-commit version drift check
```

</details>

## النصوص البرمجية

```bash
# Product (Rust — run from the repo root)
cargo build --workspace              # Build all crates (add --release for prod)
cargo test --workspace               # Run all tests
cargo check --workspace              # Type check
cargo clippy --workspace --all-targets -- -D warnings   # Lint
cargo fmt --all                      # Format
bash scripts/start-web-rust.sh       # Web dev server (wasm bundle + headless host)
cargo run -p op-host-desktop         # Desktop app (binary: openpencil-desktop)
cargo run -p op-cli -- help          # CLI (binary: op)

# Web SDK / JS tooling (run from packages/)
(cd packages && bun run lint)          # Lint the web SDK (oxlint); also: bun run format
(cd packages && bun run generate-iconify-catalog)   # Regenerate the Rust icon catalog assets

# Version synchronization (run from repository root)
scripts/sync-version.sh                            # Sync all managed versions from root Cargo.toml
tools/check-version-sync.sh                        # Verify all managed versions match root Cargo.toml
```

### تفاصيل مساحة عمل Rust

تحدّد مساحة العمل إصدار Rust في [rust-toolchain.toml](./rust-toolchain.toml). استخدم ميزة desktop-host عند اختبار تغييرات الإدخال الأصلي أو الرسم.

```bash
# Install Rust toolchain (rust-toolchain.toml auto-pins 1.94)
rustup toolchain install 1.94
rustup target add wasm32-unknown-unknown

# build / test / lint
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --target wasm32-unknown-unknown -p op-collab --no-default-features
cargo check --target wasm32-unknown-unknown -p op-host-web --no-default-features --features web  # §1.2 wasm32 invariant
cargo deny check && cargo deny --target wasm32-unknown-unknown check bans        # cargo-deny (native + wasm32 bans; CI uses cargo-deny-action@v2)
```

**حزم الدخول (`crates/`&lrm; — أهداف البناء):**

| الحزمة (crate)  | الفئة                                                                          | wasm32           |
| --------------- | -------------------------------------------------------------------------------- | ---------------- |
| op-host-web     | نقطة دخول حزمة المتصفح — wasm32 cdylib، يعرض عبر wgpu                       | ✅               |
| op-host-native  | مكتبة المضيف الأصلي — WidgetHostNative مع واجهة wgpu الخلفية (سطح المكتب والجوال)      | ❌ (أصلي فقط) |
| op-engine-ffi   | واجهة C الثنائية (ABI) للمشغّل — محرك واحد وثلاث قشور (iOS Metal / Android EGL / رسم المضيف النقطي)     | ❌ (أصلي فقط) |
| op-engine-jni   | طبقة تحويل Android JNI لـ op-engine-ffi (خيط المحرك، والسجل، واستدعاءات الرجوع)    | ❌ (أصلي فقط) |
| op-host-desktop | الملف التنفيذي لسطح المكتب `openpencil-desktop` (winit مع wgpu) — وهو أيضًا الخادم الخلفي &lrm;`--serve-web` الذي يستضيف حزمة الويب | ❌ (أصلي فقط) |
| op-cli          | أداة سطر الأوامر `op`                                                           | ❌ (أصلي فقط) |

**حزم المكتبات المشتركة:** `op-editor-core` (حالة &lrm;`.op` المرجعية)، و `op-editor-ui` (عناصر رسومية لا تعتمد على منصة مع `RenderBackend`)، و `op-editor-host-core` (آلات حالة المضيف دون نقل)، و `op-collab` (بروتوكول تعاون مفتوح دون نقل، مع التجزئة والتطبيق الدقيق)، و `op-collab-transport` (Noise/TCP الأصلي، وقبول محدود، واكتشاف اختياري على الشبكة المحلية)، و `op-mcp`، و `op-ai`، و `op-ai-skills`، و `op-codegen`، و `op-orchestrator`، و `op-figma`، و `op-git`، و `op-opmerge`، و `op-pen-loader`، و `op-design-lint`، و `op-config-store`، و `op-process-io`، و `op-acp`، و `op-i18n`، و `op-rpc-transport` — إضافةً إلى `op-collab-smoke` (مصفوفة تعاون واستعادة موثّقة بين عمليتين) و `op-smoke` (مشغّل اختبارات دورات التصميم دون واجهة). توجد مشغّلات الجوال في `packaging/`&lrm; (قشرتا `ios` و `android` فوق `op-engine-ffi` / `op-engine-jni`).

**الوحدة الفرعية:** `vendor/agent` تشير إلى `github.com/ZSeven-W/agent-rs` (بيئة تشغيل وكلاء بلغة Rust مشتركة بين المنتجات).

## المساهمة

المساهمات مرحَّب بها! راجع [CLAUDE.md](./CLAUDE.md) لتفاصيل البنية وأسلوب الكتابة البرمجية.

1. انسخ المستودع (fork) واستنسخه
2. فعّل فحص انحراف الإصدارات: `git config core.hooksPath .githooks`
3. أنشئ فرعًا: `git checkout -b feat/my-feature`
4. شغّل الفحوصات: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
5. أودِع التغييرات (commit) وفق [Conventional Commits](https://www.conventionalcommits.org/): `feat(canvas): add rotation snapping`
6. افتح طلب سحب (PR) على `main`

## خارطة الطريق

العناصر المؤشَّر عليها متاحة على `main`. راجع [ملاحظات الإصدار](https://github.com/ZSeven-W/op-studio/releases/latest) للحصول على النسخة المحزَّمة.

- [x] التصميم ثنائي الأبعاد، والمتغيرات، والمكوّنات، والاستيراد من Figma، والنماذج الأولية التفاعلية
- [x] المسرح ثلاثي الأبعاد الأصلي، والتعديل على مستوى الأجزاء، وتصدير GLB
- [x] مهارة Image-to-3D والنمذجة المنظَّمة عبر MCP وواجهة سطر الأوامر
- [x] الخط الزمني للحركة، والعروض التقديمية، والتصدير المرئي والمسموع
- [x] التعاون المباشر، وتكامل Git، وواجهة مترجمة
- [x] حزم SDK للويب للقراءة فقط والمحرر المحمول
- [ ] نظام الإضافات

## المساهمون

<a href="https://github.com/ZSeven-W/op-studio/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=ZSeven-W/op-studio" alt="Contributors" />
</a>

## الرعاة

مشروع OP Studio مجاني ومفتوح المصدر. يموّل تطويره أشخاص يجدونه مفيدًا — شكرًا لكم على إبقاء سطح الرسم مفتوحًا.

<a href="https://github.com/mrqyun" title="MrQyun">
  <img src="https://wsrv.nl/?url=github.com/mrqyun.png&w=128&h=128&mask=circle&maxage=7d" width="64" height="64" alt="MrQyun" />
</a>

شكرًا لـ **[MrQyun](https://github.com/mrqyun)** — هل تريد أن يظهر اسمك هنا أيضًا؟ **[كن راعيًا ←](https://github.com/sponsors/ZSeven-W)**

## المجتمع

<a href="https://discord.gg/h9Fmyy6pVh">
  <img src="./screenshot/logo-discord.svg" alt="Discord" width="16" />
  <strong> انضم إلينا على Discord</strong>
</a>
— اطرح أسئلتك، وشارك تصاميمك، واقترح ميزات.

**مجتمع معترف به: [LINUX DO](https://linux.do/)**

## المكتبات الخارجية المتفرعة

نحن ممتنون لمشرفي المشاريع الأصلية الذين يقوم عملنا في OP Studio على أعمالهم. تُصان هذه النسخ لحاجات التكامل الخاصة بـ OP Studio فقط:

- نسخة **[casement](https://github.com/ZSeven-W/casement)** متفرعة من **[winit](https://github.com/rust-windowing/winit)**.
- نسخة **[anthropic-agent-sdk](./vendor/anthropic-agent-sdk)** مدمجة من **[bartolli/anthropic-agent-sdk](https://github.com/bartolli/anthropic-agent-sdk)** وتُصان كنسخة متفرعة محلية.

يبقى كل مشروع خاضعًا لترخيصه الأصلي.

## التقييمات

[![MseeP.ai Security Assessment Badge](https://mseep.net/pr/zseven-w-openpencil-badge.png)](https://mseep.ai/app/zseven-w-openpencil)

## الترخيص

حقوق النشر (c) 2026 ZSeven-W — [MIT](./LICENSE)
