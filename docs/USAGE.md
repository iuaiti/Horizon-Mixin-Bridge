# HMB — Tài liệu sử dụng hoàn chỉnh

> **Horizon Mixin Bridge (HMB)** — cầu nối đưa các năng lực native của
> Horizon (mixin, host dạng `#[service]`, và các vùng chỉ native mới chạm được)
> tới các mod WASM thông qua một API ngữ nghĩa ổn định, có version
> (kiểu B). Tài liệu này là hướng dẫn sử dụng đầy đủ cho bản **v0.1**
> hiện tại: cài đặt, build, chạy kiểm chứng, dùng thử trong Horizon
> launcher, viết code WASM tiêu thụ bridge, và xử lý lỗi thường gặp.

Phiên bản tài liệu: khớp với commit `69d9e4bf1170806b9333d0f47d75002c0f44ea9e`
trên nhánh `main` của `iuaiti/Horizon-Mixin-Bridge`.

---

## Mục lục

1. [HMB là gì, không phải là gì](#1-hmb-là-gì-không-phải-là-gì)
2. [Trạng thái v0.1](#2-trạng-thái-v01--làm-được-gì-chưa-làm-được-gì)
3. [Yêu cầu hệ thống](#3-yêu-cầu-hệ-thống)
4. [Cấu trúc repo](#4-cấu-trúc-repo)
5. [Tải file .hmod](#5-tải-file-hmod)
6. [Cài đặt vào Horizon launcher](#6-cài-đặt-vào-horizon-launcher)
7. [Build thủ công bằng script](#7-build-thủ-công-bằng-script)
8. [Chạy kiểm tra](#8-chạy-kiểm-tra)
9. [Quy trình CI / Verify / Release](#9-quy-trình-ci--verify--release)
10. [Dùng HMB trong code](#10-dùng-hmb-trong-code)
11. [Wire protocol và domain/op](#11-wire-protocol-và-domainop)
12. [Lỗi thường gặp và cách xử lý](#12-lỗi-thường-gặp-và-cách-xử-lý)
13. [Câu hỏi thường gặp](#13-câu-hỏi-thường-gặp)
14. [Tài liệu liên quan](#14-tài-liệu-liên-quan)

---

## 1. HMB là gì, không phải là gì

### 1.1 HMB là gì

HMB là một **native mod** của Horizon (tên package `mod-hmb`, id `hmb`)
làm nhiệm vụ trung gian (bridge) giữa hai thế giới:

- **Phía native:** các hook/mixin của engine Horizon mà chỉ code native
  mới cài được.
- **Phía WASM:** các mod WASM chạy trong sandbox, chỉ gọi được những gì
  `mod_api` phơi ra cho WASM.

Thay vì bắt mod WASM tự chọc vào từng điểm hook của engine (kiểu A —
mong manh, đổi phiên bản engine là vỡ hàng loạt), HMB phơi ra một lớp
API **ngữ nghĩa** ổn định theo domain (kiểu B):

```text
hmb:core/v1            — handshake, kiểm tra capability, liệt kê domain
hmb:services.server/v1 — các vùng service phía server
hmb:services.client/v1 — các vùng service phía client
hmb:entity_part/v1     — EntityPart (lộ trình v0.2)
hmb:audio.* / net.udp  — mic/playback/UDP (chỉ mới mô tả trong SPEC)
```

Mỗi domain có version riêng trong đường dẫn (`/v1`), nên khi Horizon
đổi nội bộ engine, chỉ `hmb-native` cần sửa; code mod WASM giữ nguyên
mặt API.

### 1.2 HMB không phải là gì

- **Không phải** một runtime WASM khác. HMB không thay thế Wasmtime của
  Horizon; nó chỉ là native mod đứng trước phần native.
- **Không thay thế** `mod_api`. Phần lớn những gì `mod_api` đã cho
  WASM (hooks, handle dạng `Copy` có epoch, `Wire`, `PayloadCodec`…) thì
  cứ dùng trực tiếp `mod_api`, không cần qua HMB.
- **Không cho phép** WASM gọi tùy ý hàm native. Mọi truy cập đều qua
  domain/op đã định nghĩa, có permission policy mặc định từ chối các
  thao tác nguy hiểm (xem mục 10.4).
- **Không phải** bản build sẵn của engine. File `.hmod` chỉ chứa
  source của mod; launcher tự compile trên máy người dùng bằng SDK đã
  fetch (xem mục 6).

---

## 2. Trạng thái v0.1 — làm được gì, chưa làm được gì

Bảng này là sự thật hiện tại của repo, không phải quảng cáo. Mọi khẳng
định "đã kiểm chứng" ở đây đều chỉ tới các run GitHub Actions đã xanh.

| Hạng mục | Trạng thái |
|---|---|
| `hmb-protocol` (crate độc lập) | Đã có — compile + test độc lập, dùng cho WASM authors |
| `hmb-sdk` (crate độc lập) | Đã có — compile + test độc lập |
| `hmb-native` / `mod-hmb` | Đã có — standalone launcher mod, vendor `protocol.rs` + `sdk.rs`, Hooks vô điều kiện, một dependency duy nhất `horizon-mod-api` tại `.horizon/sdk/api/...` |
| Mixin `tick_head` (HEAD trên `tick_block_entities`) | Đã kiểm chứng plan/apply bằng tool `horizon-mixins` trên Actions (patch-workspace kiểu launcher) |
| Compile `mod-hmb` trong layout SDK đã fetch | Đã kiểm chứng bằng `tools/sdk_api_source.py build` + `cargo test` trên Actions |
| Transport `hmb_call` từ WASM → native | **Chưa nối được** — điểm khởi tạo Wasmtime (`WasmMod::instantiate`) là `pub(crate)`, không có marker `#[replaceable]`, nên mixin bị từ chối. Đây là giới hạn upstream, xem SPEC §3.2 |
| Domain `hmb:entity_part/v1` | Chỉ mới nằm trong constants; API dự kiến v0.2 |
| Domain `hmb:audio.*`, `hmb:net.udp/v1` | Chỉ mới mô tả trong SPEC §5.4, chưa implement |

Hệ quả thực tế cần hiểu trước khi dùng:

1. Bạn **cài và build được** `mod-hmb` trong launcher (đây là thứ đã
   sửa xong — lỗi `workspace source is refused` trong các bản trước
   không còn).
2. Bạn **chưa gọi được** từ mod WASM sang native qua `hmb_call` vì
   seam upstream chưa mở. Phần SDK phía WASM đã xong và test bằng fake
   transport; khi upstream cho phép `#[replaceable]` ở điểm khởi tạo
   Wasmtime, chỉ cần nối một namespace `hmb` vào linker là thông
   toàn bộ domain mà không đổi API.
3. Mixin `tick_head` hiện chỉ để chứng minh cấu trúc native-route
   (HEAD quan sát lúc vào hàm `tick_block_entities`), chưa phải tính
   năng cho người dùng cuối.

---

## 3. Yêu cầu hệ thống

### 3.1 Để cài và chạy trong Horizon launcher (người dùng cuối)

- Horizon launcher với một build game tương thích pin:
  - game `26.3`
  - Horizon revision `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`
  - horizon-mixins revision `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`
- Không cần cài Rust thủ công: launcher tự dùng toolchain đã đóng gói
  (Rust 1.99.1) khi bấm Build.

### 3.2 Để clone repo và kiểm tra cấu trúc (không build native)

- Python 3.11 trở lên (chỉ dùng thư viện chuẩn).
- Không bắt buộc có `git`/`cargo` trên máy để chạy phần kiểm tra
  cấu trúc Python; phần `cargo test` cần Rust như mọi workspace Rust
  bình thường.

### 3.3 Để tự kiểm chứng toàn bộ trên GitHub Actions

- Tài khoản GitHub có quyền push vào fork/repo của bạn.
- Mọi bước build nặng (fetch source Horizon/mixins theo pin, build
  tool `horizon-mixins`, sinh layout SDK, compile mod) đều chạy trên
  runner GitHub — không chạy trên máy của bạn.

---

## 4. Cấu trúc repo

```text
Horizon-Mixin-Bridge/
├── Cargo.toml                  # workspace gốc: CHỈ gồm hmb-protocol + hmb-sdk
├── SPEC.md                     # đặc tả kiến trúc đầy đủ (đọc phần này để hiểu thiết kế)
├── README.md                   # tổng quan ngắn
├── docs/
│   └── USAGE.md                # tài liệu này
├── crates/
│   ├── hmb-protocol/           # wire schema, domain/op, limits, HmbError (0 dependency)
│   │   └── src/lib.rs
│   ├── hmb-sdk/                # API phía guest/WASM dùng: Transport trait + helpers
│   │   └── src/lib.rs
│   └── hmb-native/             # mod launcher standalone — đây là cái được đóng gói .hmod
│       ├── Cargo.toml          # name = "mod-hmb", dependency duy nhất horizon-mod-api
│       ├── horizon-mod.toml    # manifest mod: id "hmb", pin horizon/mixins, 1 mixin row
│       └── src/
│           ├── lib.rs          # PermissionPolicy, HmbNative dispatch, HmbHooks
│           ├── protocol.rs     # bản vendor của hmb-protocol (để qua được launcher)
│           ├── sdk.rs          # bản vendor của hmb-sdk
│           └── mixins/
│               └── tick_head.rs  # helper của mixin HEAD tick_head
├── scripts/
│   ├── check.py                # chạy toàn bộ kiểm tra cấu trúc Python
│   └── pack_hmod.py            # đóng gói crates/hmb-native thành .hmod
├── tests/
│   ├── test_structure.py       # cấu trúc crate/manifest/workflow
│   ├── test_spec_consistency.py  # SPEC vs constants trong code
│   └── test_hmod_pack.py       # nội dung .hmod + manifest + pin
└── .github/workflows/
    ├── ci.yml                  # push/PR: check + cargo test + pack .hmod
    ├── verify.yml              # push/PR/dispatch: kiểm chứng với SDK/mixins pin thật
    └── release.yml             # tag v*: build release + tạo GitHub Release kèm .hmod
```

Điểm quan trọng về cấu trúc: `hmb-native` **cố ý nằm ngoài** workspace
gốc. Launcher từ chối mọi dependency kiểu `workspace = true`
(`workspace source is refused`), nên mod native phải là một crate
độc lập, tự khai báo version/edition/license, và chỉ phụ thuộc vào SDK
đã fetch tại `.horizon/sdk/api/crates/horizon-mod-api`. Phần protocol
và SDK được nhúng (vendor) thẳng vào `src/protocol.rs` và
`src/sdk.rs` để mod tự chứa; hai crate độc lập ở gốc vẫn giữ nguyên
cho tác giả mod WASM dùng.

---

## 5. Tải file .hmod

Có ba cách, chọn một:

### 5.1 Từ GitHub Actions artifact (cách hay dùng nhất)

1. Mở tab **Actions** của repo `iuaiti/Horizon-Mixin-Bridge`.
2. Chọn run **CI** mới nhất ở nhánh `main` có trạng thái xanh.
3. Cuộn xuống mục **Artifacts**, tải `hmb-hmod-<sha>`.
4. Giải nén file tải về — bên trong có `hmb.hmod` (đây mới là file
   cài vào launcher).

### 5.2 Từ GitHub Release

1. Mở trang **Releases** của repo.
2. Chọn bản release `v*` mới nhất (nếu đã có tag).
3. Tải file đính kèm `hmb.hmod`.

### 5.3 Tự đóng gói bằng script (xem mục 7)

Chạy `python3 scripts/pack_hmod.py` trong thư mục repo; file xuất ra
tại `target/horizon-mod/hmb.hmod`.

> Lưu ý: `.hmod` là một file ZIP với `horizon-mod.toml` ở thư mục
> gốc. Bạn không cần giải nén nó trước khi cài — launcher đọc trực
> tiếp. Việc giải nén chỉ để xem nội dung kiểm tra.

Nội dung `.hmod` hiện tại gồm đúng 6 file:

```text
horizon-mod.toml
Cargo.toml
src/lib.rs
src/mixins/tick_head.rs
src/protocol.rs
src/sdk.rs
```

---

## 6. Cài đặt vào Horizon launcher

1. Mở Horizon launcher, vào mục **Mods** (Installed mods).
2. Nếu đã cài bản HMB cũ: gỡ bản cũ trước, tránh launcher build nhầm
   thư mục cũ còn sót dependency workspace.
3. Cài file `hmb.hmod` vừa tải (nút cài mod của launcher).
4. Mở chi tiết mod `hmb`, bấm **Build** (nút "xây dựng").
5. Launcher sẽ:
   - kiểm tra `Cargo.toml` của mod,
   - fetch/cấp SDK vào `.horizon/sdk/api/` theo pin trong
     `horizon-mod.toml`,
   - compile `mod-hmb` bằng rustc của Horizon và áp dụng mixin row.
6. Build xong không báo đỏ nữa là cài thành công.

Nếu Build vẫn báo đỏ, mở `Show log` trong launcher, chụp nguyên văn
thông báo lỗi gửi kèm issue — đối chiếu với mục 12 trước khi kết luận
là lỗi mới.

---

## 7. Build thủ công bằng script

Trong thư mục gốc của repo:

```bash
# Kiểm tra cấu trúc + toàn bộ test Python
python3 scripts/check.py

# Đóng gói .hmod từ crates/hmb-native/
python3 scripts/pack_hmod.py
# → target/horizon-mod/hmb.hmod

# Đóng gói tới đường dẫn tùy chọn
python3 scripts/pack_hmod.py --out /duong/dan/hmb.hmod

# Đóng gói từ thư mục mod khác (hữu ích khi thử nghiệm)
python3 scripts/pack_hmod.py --mod-dir crates/hmb-native --out target/horizon-mod/hmb.hmod
```

`pack_hmod.py` chỉ dùng thư viện chuẩn của Python, không cần mạng.
File chọn để đóng gói bám theo đúng quy tắc của
`horizon-mod-package` phía upstream: manifest ở đầu, `Cargo.toml`/
`Cargo.lock`/`build.rs` nếu có, `src/**/*.rs|toml`, và các file
gốc kiểu `README*`/`LICENSE*`; thư mục `.git`, `target`, và
`.horizon` bị bỏ qua. Ghi file qua `.hmod.partial` rồi đổi tên,
nên một lần đóng gói lỗi giữa chừng không phá file .hmod cũ.

Kiểm tra cargo cho hai crate độc lập ở gốc:

```bash
cargo test --workspace
cargo build --workspace
```

Lưu ý: hai lệnh trên **không** biên dịch `hmb-native` (vì nó nằm
ngoài workspace). Muốn biên dịch `hmb-native` thật thì phải có layout
SDK đã fetch — cách chuẩn là để workflow Verify làm việc đó trên
Actions (mục 9), hoặc tự fetch SDK vào `.horizon/sdk/api/` trong
thư mục `crates/hmb-native/` rồi chạy `cargo test` tại đó.

---

## 8. Chạy kiểm tra

### 8.1 Kiểm tra cấu trúc (nhanh, không cần mạng/toolchain Rust)

```bash
python3 scripts/check.py
```

Lệnh này kiểm tra `Cargo.toml` gốc parse được và mọi member tồn tại,
rồi chạy ba suite unittest:

| Suite | Kiểm tra gì |
|---|---|
| `tests/test_structure.py` | Cây crate, manifest standalone của `mod-hmb` (version/edition/license literal, không `.workspace`, không `[features]`, không `build.rs`, đúng một dependency SDK), các chuỗi khóa trong workflow |
| `tests/test_spec_consistency.py` | `SPEC.md` còn nhắc các khái niệm lõi (`session_epoch`, domain audio/udp, `AtomicBool`…) và constants trong protocol khớp lộ trình |
| `tests/test_hmod_pack.py` | Đóng gói ra đúng tập file, manifest `id`/`api`/`capabilities`, đúng hai pin revision, workflow dùng đúng phiên bản action |

Kết quả cuối in `OVERALL: PASS` mới tính là đạt.

### 8.2 Kiểm tra Rust cho hai crate gốc

```bash
cargo test --workspace
cargo build --workspace
```

Phạm vi bao phủ thật của lệnh này là `hmb-protocol` và `hmb-sdk`.
Tên gọi `--workspace` dễ gây hiểu nhầm là đã test cả `hmb-native` —
không phải, `hmb-native` nằm ngoài workspace theo thiết kế (mục 4).

### 8.3 Kiểm chứng đầy đủ (chỉ trên GitHub Actions)

Push lên nhánh `main` (hoặc bấm chạy tay workflow **Verify pinned
SDK**) để runner tự:

1. Fetch source Horizon và horizon-mixins đúng pin từ GitLab.
2. Build tool `horizon-mixins` từ source đã pin.
3. Dựng patch-workspace kiểu launcher, chạy `plan` + `apply` cho
   mixin `tick_head`, `cargo check` bản đã áp dụng.
4. Sinh layout SDK đã fetch bằng `tools/sdk_api_source.py build`
   của chính Horizon, rồi `cargo test` `mod-hmb` trong layout đó.

Đây là bằng chứng compile thật trước SDK thật — xem trạng thái các run
gần nhất trong tab Actions của repo.

---

## 9. Quy trình CI / Verify / Release

Cả ba workflow đều dùng các action phiên bản Node 24
(`actions/checkout@v7`, `actions/setup-python@v7`,
`actions/upload-artifact@v7`) để không dính cảnh báo hết hạn Node 20.

### 9.1 CI (`.github/workflows/ci.yml`)

Kích hoạt: mọi đợt push và pull request.

1. Checkout repo.
2. Cài Rust toolchain mặc định.
3. Cài Python 3.11.
4. `python3 scripts/check.py`
5. `cargo test --workspace` (protocol + sdk)
6. `cargo build --workspace`
7. `python3 scripts/pack_hmod.py`
8. Upload artifact `hmb-hmod-<sha>` chứa `hmb.hmod` — tải artifact
   này để cài vào launcher (mục 5.1).

### 9.2 Verify (`.github/workflows/verify.yml`)

Kích hoạt: push, pull request, và chạy tay (`workflow_dispatch`).

Các bước theo thứ tự: checkout → cài Rust **1.99.1 đúng pin** → fetch
Horizon `11cd4438…` từ GitLab → fetch horizon-mixins `e59da909…`
từ GitLab → build tool `horizon-mixins` → dựng patch-workspace +
bundle đã retarget → `horizon-mixins plan` → `horizon-mixins apply`
→ `cargo check` patch workspace → sinh layout `.horizon/sdk/api`
bằng `sdk_api_source.py build` và `cargo test` `mod-hmb` trong
layout đó → upload artifact `hmb-verify-<sha>`.

Hai điểm kỹ thuật đáng biết trong workflow này:

- Checkout GitLab nguyên thủy có symlink (`CLAUDE.md → AGENTS.md`);
  tool `horizon-mixins` từ chối staged input chứa symlink, nên
  workflow tự dereference mọi symlink trước khi chạy tool.
- Launcher thật chạy `horizon-mixins` trên bản sao đã qua bước sinh
  code của `api_gen::patch::generate` (bản này đã loại các attribute
  `#[horizon_loop]`…), chứ không chạy trên source gốc. Workflow
  Verify mô phỏng đúng đường đó bằng một patch-workspace tối thiểu
  chứa đúng target `tick_block_entities` — vì vậy kết quả plan/apply
  là thật, nhưng chưa phải bằng chứng chạy toàn bộ `generate()` trên
  index gốc.

### 9.3 Release (`.github/workflows/release.yml`)

Kích hoạt: push tag `v*`, hoặc chạy tay.

1. Chạy các kiểm tra Python như CI.
2. `cargo test --workspace`, `cargo build --workspace --release`.
3. Đóng gói `hmb.hmod`, upload artifact `hmb-hmod-<tag>`.
4. Nếu kích hoạt từ tag: tạo GitHub Release kèm file `hmb.hmod`
   (bằng `softprops/action-gh-release@v2`).

### 9.4 Muốn kích hoạt lại một workflow

Vào tab Actions → chọn workflow → **Run workflow** (với Verify và
Release). Với CI, chỉ cần push một commit mới lên nhánh.

---

## 10. Dùng HMB trong code

Phần này dành cho người viết mod. Tùy vai trò mà bạn dùng phần khác
nhau.

### 10.1 Viết mod WASM tiêu thụ bridge (vai trò chính)

Nguyên tắc bắt buộc: **kiểm tra capability trước, hỏng thì hạ cấp êm**
(graceful degradation). Mod của bạn phải chạy bình thường khi người
dùng không cài `hmb-native`.

Ba thao tác nền từ `hmb-sdk`:

```rust
use hmb_sdk::{capabilities, has_capability, is_available, protocol_version};

// Probe rẻ nhất: bridge có phản hồi không
let up: bool = is_available(&transport);

// Domain cụ thể của HMB có sẵn không
let co: bool = has_capability(&transport, "hmb:services.server/v1");

// Liệt kê mọi domain bridge đang phơi ra
let domains: Vec<String> = capabilities(&transport)?;

// Version giao thức (hiện tại = 1)
let v: u32 = protocol_version(&transport)?;
```

Trong đó `transport` là một đối tượng hiện thực trait `Transport`
(`fn call(&self, domain: &str, op: u32, payload: &[u8]) -> Result<Vec<u8>>`).
Ở bản v0.1, transport production nối vào namespace `hmb` của
Wasmtime **chưa được mở upstream** (mục 2), nên khi tự viết thử
nghiệm, hãy hiện thực `Transport` bằng fake trong test như chính
test của `hmb-sdk` đang làm, và thiết kế code sao cho việc thay
transport thật sau này chỉ là thay một đối tượng, không sửa logic.

Ví dụ mẫu (bản nháp — chữ ký `#[service]` chính xác đang chờ đối
chiếu với `surface.json` của bản SDK đã pin):

```rust
use mod_api::{Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct WelcomeStatsMod;

#[mod_api::horizon_mod]
impl Hooks for WelcomeStatsMod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        // Hạ cấp êm khi không có hmb-native
        if hmb_sdk::has_capability("hmb:services.server/v1") {
            if let Ok(levels) = hmb_sdk::services::server::list_levels(host) {
                if let Some(player) = host.player(event.player) {
                    let msg = format!("Welcome, {}! Active dimensions: {}", event.name, levels.len());
                    let _ = player.tell(host, Text::literal(msg));
                }
            }
        }
    }
}
```

Các hàm phía guest hiện có trong `hmb-sdk`:

| Hàm | Domain/op | Ghi chú |
|---|---|---|
| `protocol_version(&t)` | `hmb:core/v1` op 1 | Trả version giao thức |
| `protocol_version_with_host(&t, host)` | như trên | Bản có kèm witness chỉ-đọc |
| `is_available(&t)` | như trên | `false` khi bridge vắng mặt/lỗi |
| `has_capability(&t, domain)` | `hmb:core/v1` op 2 | Payload là chuỗi domain đã encode |
| `capabilities(&t)` | `hmb:core/v1` op 3 | Danh sách domain dạng `Vec<String>` |
| `services::server::list_levels(&t, host)` | `hmb:services.server/v1` op 1 | Đếm level đã nạp; cần server witness |
| `services::client::instance_groups(&t, host)` | `hmb:services.client/v1` op 1 | Đếm instance group; cần client witness |

### 10.2 An toàn theo phía (host witness)

SDK dùng các trait witness rỗng để lỗi "gọi nhầm phía" thành lỗi
compile thay vì lỗi runtime:

- `ReadHost` — host chỉ đọc/dùng chung.
- `ServerHostWitness` — bắt buộc cho các thao tác phía server.
- `ClientHostWitness` — bắt buộc cho các thao tác phía client.

Hàm nào cần phía nào thì chữ ký của nó đòi đúng witness đó. Đây là
marker tạm thời: khi SDK được vendor đầy đủ, chúng sẽ được thay bằng
kiểu host thật (`&dyn Host`, `&mut dyn ServerHost`,
`&mut dyn ClientHost`) nhưng giữ nguyên kỷ luật chữ ký.

### 10.3 Bên trong `hmb-native` (phía native mod)

Các thành phần chính trong `crates/hmb-native/src/lib.rs`:

- `PermissionPolicy` — tập quyền được cấp; mặc định từ chối các
  thao tác nguy hiểm (10.4).
- `capability::*` — hằng domain được phép ở chế độ mặc định.
- `HmbNative` — bộ dispatch: nhận `(domain, op, payload)`, kiểm
  tra thứ tự budget → domain → quyền → op, rồi mới chuyển xuống
  backend. Hiện thực `crate::sdk::Transport` ngay trong native mod.
- `EngineBackend` — stub backend; mọi lệnh chạm engine thật tại đây
  trả `BackendUnavailable` cho tới khi nối seam upstream.
- `HmbHooks` — `Hooks` của mod `hmb`: theo dõi vòng đời phiên
  (`session_epoch` tăng ở `client_player_logging_in`, các hook
  logout/unload hiện là no-op có chủ đích). Hooks là **vô điều kiện**
  vì route prebuilt của launcher từ chối mod có bảng `[features]`
  khác rỗng — bản cũ dùng feature `horizon` để gác cổng Hooks là
  nguyên nhân một phần khiến mod không build được trong launcher.

Dispatch phía native xử lý các op `core` thật (trả version, trả lời
has-capability, liệt kê domain, kiểm tra giới hạn kích thước payload).
Op `LIST_LEVELS` và mọi domain/op còn lại tại v0.1 trả lỗi rõ ràng
(`BackendUnavailable` hoặc `UnsupportedOp`) chứ không giả vờ thành
công — mod WASM vì thế hạ cấp êm thay vì nhận dữ liệu rỗng giả.

### 10.4 Permission policy mặc định

Mặc định **cho phép**: đọc core, đọc services phía server/client.
Mặc định **từ chối**:

- `commands.run` (chạy lệnh tùy ý)
- `runtime_levels.delete` (xóa level lúc runtime)
- `audio.mic:stream` (mở luồng mic — domain audio chỉ mới ở SPEC)
- `net.udp:send` (gửi UDP tùy ý — domain udp chỉ mới ở SPEC)

Muốn mở một quyền nguy hiểm phải cấp tường minh vào
`PermissionPolicy` khi khởi tạo `HmbNative`. Đây là quyết định cố
ý: native bridge quyền lực ngang mixin, nên mặc định phải an toàn.

### 10.5 Thêm một mixin mới (cho người đóng góp)

1. Thêm hàng `[[native.mixin]]` vào
   `crates/hmb-native/horizon-mod.toml` với `id`, `target`,
   `kind` (`HEAD`/`RETURN`/…), `helper`, `bindings`.
2. Viết helper trong 1 file duy nhất: **đúng một** hàm private trần,
   không có inner doc comment (`//!…`), và tên tham số phải khớp
   **chính xác** tên binding (ví dụ `game`, không phải `_game`).
   Tool `horizon-mixins` kiểm tra cả hai điều kiện này rất gắt.
3. Chạy tay workflow **Verify pinned SDK** trên Actions để xem
   `plan`/`apply` có qua không — đừng kết luận trên máy local.
4. Nhớ rằng target thuộc các module `game.*` được sinh tự động qua
   `include!` từ `OUT_DIR`; indexer chạy trên source gốc có thể
   không thấy chúng. Đường launcher (patch-workspace đã sinh code)
   mới là đường chuẩn — workflow Verify mô phỏng đúng đường đó.

---

## 11. Wire protocol và domain/op

### 11.1 Codec

Định dạng hiện tại là codec placeholder độc lập: little-endian, tự
định vị (self-delimiting), giới hạn độ sâu cấu trúc. Khi SDK được nối
đầy đủ nó sẽ được thay bằng `mod_api::Wire` của Horizon mà không đổi
hợp đồng domain/op.

Giới hạn cứng (`limits`):

| Hằng | Giá trị | Ý nghĩa |
|---|---|---|
| `MAX_WIRE_BYTES` | 1 MiB (1048576) | Kích thước payload tối đa |
| `MAX_DEPTH` | 32 | Độ sâu lồng cấu trúc tối đa |
| `AUDIO_FRAME_SAMPLES` | 960 | Mẫu/frame audio (48 kHz × 20 ms) — cho SPEC §5.4 |
| `AUDIO_RING_FRAMES` | 12 | Số frame đệm vòng (≤ 250 ms) — cho SPEC §5.4 |
| `UDP_MAX_PAYLOAD` | 1400 bytes | Payload UDP tối đa — cho SPEC §5.4 |

Vượt giới hạn kích thước trả `BudgetExceeded`; byte thừa sau khi
decode trả `WireDecode`.

### 11.2 Domain và op

Domain constants (`hmb-protocol`, cũng được vendor trong native):

| Domain | Hằng | Op đã định nghĩa |
|---|---|---|
| `hmb:core/v1` | `domain::CORE` | 1 = PROTOCOL_VERSION, 2 = HAS_CAPABILITY, 3 = CAPABILITIES |
| `hmb:services.server/v1` | `domain::SERVICES_SERVER` | 1 = LIST_LEVELS, 2 = RUN_COMMAND, 3 = RUN_COMMAND_WITH_OUTPUT, 4 = PROFILES_RESOLVE, 5 = RUNTIME_LEVEL_OPEN, 6 = RUNTIME_LEVEL_UNLOAD, 7 = RUNTIME_LEVEL_DELETE |
| `hmb:services.client/v1` | `domain::SERVICES_CLIENT` | 1 = INSTANCE_GROUPS, 2 = CLIENT_SESSION |
| `hmb:entity_part/v1` | `domain::ENTITY_PART` | chưa có op (lộ trình v0.2) |
| `hmb:audio.mic/v1` | `domain::AUDIO_MIC` | 1 = STREAM_OPEN, 2 = STREAM_FRAME, 3 = STREAM_CLOSE (SPEC §5.4) |
| `hmb:audio.playback/v1` | `domain::AUDIO_PLAYBACK` | dùng chung op audio ở trên |
| `hmb:audio.opus/v1` | `domain::AUDIO_OPUS` | dùng chung op audio ở trên |
| `hmb:net.udp/v1` | `domain::NET_UDP` | 1 = SEND, 2 = RECV (SPEC §5.4) |

`domain::ALL` chứa cả 8 domain để liệt kê nhanh.

### 11.3 Mã lỗi `HmbError`

| Biến thể | Chuỗi hiển thị | Khi nào gặp |
|---|---|---|
| `BridgeUnavailable` | `bridge unavailable` | Không có bridge/transport chết |
| `UnsupportedDomain` | `unsupported domain` | Domain lạ |
| `UnsupportedOp` | `unsupported op` | Op không tồn tại trong domain |
| `PermissionDenied` | `permission denied` | Thiếu quyền trong policy |
| `WrongPhase` | `wrong phase` | Gọi sai giai đoạn nạp mod |
| `WrongSide` | `wrong side` | Gọi nhầm phía server/client |
| `BudgetExceeded` | `budget exceeded` | Vượt giới hạn kích thước/độ sâu |
| `WireDecode` | `wire decode error` | Payload hỏng hoặc còn byte thừa |
| `ReentrancyBlocked` | `reentrancy blocked` | Gọi đệ quy bị chặn |
| `BackendUnavailable` | `backend unavailable` | Backend engine chưa nối (v0.1) |
| `EngineError(msg)` | `engine error: <msg>` | Lỗi từ engine kèm thông điệp |

Mod WASM nên phân biệt hai nhóm: `BridgeUnavailable`/`BackendUnavailable`
là tín hiệu "hạ cấp êm, coi như không có bridge"; các lỗi còn lại là
lỗi thật trong payload/op và nên được xử lý/log.

---

## 12. Lỗi thường gặp và cách xử lý

### 12.1 `workspace source is refused; use crates.io with Cargo.lock`

Nguyên nhân: `Cargo.toml` của mod còn dependency kiểu
`hmb-protocol.workspace = true` (hoặc bất kỳ selector `workspace`/
`git`/`registry` nào). Launcher chỉ chấp nhận dependency
crates.io có `Cargo.lock`, hoặc path tới SDK đã fetch.

Cách xử lý: dùng bản `.hmod` mới nhất từ mục 5 (đã là standalone
`mod-hmb`, một dependency duy nhất tại
`.horizon/sdk/api/crates/horizon-mod-api`). Nếu tự đóng gói từ
source, đảm bảo không còn chuỗi `.workspace` trong
`crates/hmb-native/Cargo.toml` — test cấu trúc sẽ bắt lỗi này.

### 12.2 `Cargo.toml has no horizon-mod-api dependency`

Nguyên nhân: manifest thiếu dependency `horizon-mod-api` không điều
kiện trong bảng `[dependencies]`.

Cách xử lý: giữ đúng dòng
`horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }`.
Đừng bọc nó trong feature hay target table — launcher đọc bảng
`[dependencies]` không điều kiện.

### 12.3 Mod bị từ chối vì có bảng `[features]` khác rỗng

Nguyên nhân: route prebuilt của launcher từ chối mod có `[features]`
hoặc build script, vì đường rustc trực tiếp không kích hoạt feature
được.

Cách xử lý: `mod-hmb` không có `[features]` và không có `build.rs`;
Hooks viết vô điều kiện. Đừng thêm feature gate quanh Hooks nữa.

### 12.4 `E0405: cannot find trait ServerHostWitness/ClientHostWitness`

Nguyên nhân: các submodule `services::server`/`services::client`
trong bản vendor dùng witness trait nhưng thiếu import (dòng import
`use super::super::*` của bản gốc không tự chuyển thành import
tường minh khi vendor).

Cách xử lý: đảm bảo có
`use crate::sdk::{Transport, ServerHostWitness};` trong
`services::server` và
`use crate::sdk::{Transport, ClientHostWitness};` trong
`services::client` của `crates/hmb-native/src/sdk.rs`. Đã sửa ở
các commit `9ba13a69` trở đi; nếu bạn gặp lỗi này là đang dùng bản
vendor cũ.

### 12.5 Warning `unused import: WireEncode`

Nguyên nhân: hai submodule services import `WireEncode` nhưng không
dùng (chỉ decode). Đã dọn ở commit `69d9e4bf`. Nếu còn thấy, bạn
đang ở bản cũ — cập nhật lên `main` mới nhất.

### 12.6 `E_INVALID_HELPER` / `E_INVALID_BINDING` khi thêm mixin

Nguyên nhân: helper chứa inner doc comment, nhiều hơn một hàm, hoặc
tên tham số không khớp tên binding.

Cách xử lý: helper là đúng một hàm private trần; tên tham số bằng
đúng tên binding (xem 10.5). Đừng chèn `//!…`, đừng đổi `game`
thành `_game`.

### 12.7 `E_TARGET_NOT_FOUND` cho target thuộc `game.*`

Nguyên nhân: các module `game.*` được sinh qua `include!` từ
`OUT_DIR`; indexer của `horizon-mixins` chạy trên source gốc
không thấy chúng; cộng thêm attribute `#[horizon_loop]` sẽ bị tool
từ chối dạng unsupported macro.

Cách xử lý: đây là giới hạn đã biết của đường chạy tool trên source
gốc. Launcher chạy tool trên bản sao patch-workspace đã sinh code và
loại attribute đó; workflow Verify mô phỏng đúng đường này. Đừng cố
sửa bằng cách đổi tên target trên source gốc.

### 12.8 `E_INVALID_PATH: symlinks are not supported in staged inputs`

Nguyên nhân: checkout Horizon từ GitLab chứa symlink (`CLAUDE.md` là
liên kết tương đối tới `AGENTS.md`).

Cách xử lý: dereference mọi symlink trong cây staging trước khi đưa
vào tool (workflow Verify đã làm sẵn). Khi tự chạy tool thủ công,
nhớ bước này — và symlink tương đối phải giải từ thư mục chứa nó,
không phải từ thư mục hiện hành.

### 12.9 Build trên máy báo thiếu `horizon-mod-api`

Nguyên nhân: mod standalone cần layout SDK tại
`.horizon/sdk/api/`, thư mục này không có trong repo (bị
`.gitignore` loại) và chỉ tồn tại sau khi fetch SDK.

Cách xử lý: để launcher fetch khi Build, hoặc dùng workflow Verify
trên Actions (nơi layout được sinh bằng
`sdk_api_source.py`). Đừng cố thêm path dependency trỏ vào
source Horizon trong máy bạn vào `Cargo.toml` của mod — launcher sẽ
từ chối.

### 12.10 `python3 scripts/check.py` báo FAIL

Đọc output theo thứ tự: lỗi workspace (member thiếu) → từng suite.
Hầu hết các FAIL trong thực tế là do sửa cấu trúc (đổi crate, đổi
manifest, đổi tên file trong `.hmod`) mà chưa cập nhật kỳ vọng
trong `tests/`. Sửa code hay sửa test phải đi thành một commit,
không để check đỏ mà push tiếp.

---

## 13. Câu hỏi thường gặp

**HMB có thay thế được Fabric API không?**
Đó là cảm hứng thiết kế (kiểu B: API ngữ nghĩa ổn định, version theo
domain), nhưng HMB là cầu nối cho Horizon chứ không phải một modloader
mới. Phần `mod_api` của Horizon vẫn là nền; HMB chỉ bổ sung những
vùng `mod_api` chưa phơi cho WASM.

**Ở v0.1, mod WASM của tôi gọi sang native được chưa?**
Chưa — transport `hmb_call` bị chặn ở seam upstream (mục 2). Phần
giao thức, SDK phía guest và dispatch phía native đều đã xong và có
test; khi upstream mở `#[replaceable]` ở điểm khởi tạo Wasmtime,
việc nối là thêm namespace `hmb` vào linker, không đổi API.

**Vì sao `hmb-native` không nằm trong workspace gốc?**
Vì launcher từ chối dependency `workspace = true` và bắt buộc khai
báo `horizon-mod-api` tại đường dẫn fetch cố định. Một mod native
đúng chuẩn launcher là một crate độc lập; phần dùng chung được vendor
vào trong mod.

**Vì sao không dùng feature `horizon` để gác Hooks như trước?**
Vì route prebuilt của launcher từ chối mọi mod có bảng `[features]`
khác rỗng. Hooks vô điều kiện mới build được trong launcher; đánh đổi
là `hmb-native` không còn biên dịch được bằng `cargo test`
thông thường khi thiếu layout SDK — việc đó do workflow Verify đảm
nhiệm.

**Mixin `tick_head` có làm gì cho người chơi không?**
Chưa. Nó là HEAD mixin quan sát điểm vào
`tick_block_entities`, tồn tại để chứng minh toàn bộ đường
native-route (manifest → plan → apply → compile) là thật. Tính năng
cho người dùng cuối sẽ nằm ở các domain phía trên, theo lộ trình
trong SPEC.

**Tôi muốn một tính năng engine mới cho WASM thì làm thế nào?**
Đi theo thứ tự: (1) nếu đã có trong `mod_api` cho WASM thì dùng
thẳng; (2) nếu là vùng dịch vụ (service) thì thuộc lộ trình bridge
v0.1 khi seam mở; (3) `EntityPart` là v0.2; (4) tính năng engine riêng
thì theo các slot `hmb:ext.*` ở v0.3+. Đừng thêm op trơ vào
`hmb:core/v1` — mỗi năng lực là một domain có version riêng.

**Audio/UDP voice chat có dùng được không?**
Hiện tại mới là thiết kế trong SPEC §5.4 (mic mặc định từ chối,
48 kHz mono, frame 20 ms, ring ≤ 250 ms, UDP ≤ 1400 byte ghim theo
địa chỉ server game). Constants đã có trong protocol để khóa thiết
kế, nhưng chưa có implement.

---

## 14. Tài liệu liên quan

- `SPEC.md` — đặc tả kiến trúc: topology, transport,
  mô hình lỗi, bất biến an toàn, vòng đời phiên, lộ trình domain.
- `README.md` — tổng quan ngắn và bảng trạng thái.
- `crates/hmb-native/horizon-mod.toml` — manifest thật của mod:
  pin, capabilities, và mixin row kèm chú thích hợp đồng helper.
- Upstream trên GitLab: `horizon-rust/horizon` và
  `horizon-rust/horizon-mixins` tại đúng hai revision đã pin
  (xem mục 3.1).
