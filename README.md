# Taiwan Water Use — Who holds water rights, who uses how much

> **Pain point:** Water allocation debates lack accessible numbers. This aggregates water rights by county, basin and purpose with sector use trends.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-use && cd taiwan-water-use && cargo run --release → http://127.0.0.1:8906`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣水權與用水統計（taiwan-water-use）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-water-use)](https://github.com/thorughbred78ai-svg/taiwan-water-use/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-use.git && cd taiwan-water-use && cargo run --release`，然後開啟 <http://127.0.0.1:8906>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-water-use/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。台灣水資源開放系列 #8。

Rust axum 單一服務，彙總經濟部水利署免金鑰開放資料：中央主管機關有效水權（縣市／水系／用水標的／狀照類別件數與登記引用水量）、農業／工業／生活用水歷年趨勢、縣市別自來水生活用水，並提供 CSV 下載與使用者 CSV 匯入彙總。只呈現彙總統計，不呈現水權人姓名等個資；匯入 CSV 的個資欄位於匯入時即捨棄。

## 資料來源（實測）

以下來源於 2026-12-25 實測，免金鑰可取得且品質足夠才串接；未串接者明標原因，不假造資料：

| 來源 | 上游 | 金鑰 | 實測結果（2026-12-25） | 本服務 API |
|---|---|---|---|---|
| 水權統計資料（中央主管機關有效水權） | [data.gov.tw/dataset/36696](https://data.gov.tw/dataset/36696)／`opendata.wra.gov.tw/api/v2/03be73eb-…` | 免 | 200，2026-10 月快照 2,045 件（水權狀 1,721／臨時用水 324），19 縣市、22 水系，年登記引用水量加總約 1,014.59 億立方公尺（含水力非耗水引用 819.57 億） | `GET /api/water-rights` |
| 自來水生活用水量統計（縣市別） | [data.gov.tw/dataset/8316](https://data.gov.tw/dataset/8316)／`opendata.wra.gov.tw/api/v2/76249361-…` | 免 | 200，2008–2025 年、每年 22 縣市；2025 年合計約 23.82 億立方公尺 | `GET /api/county-domestic` |
| 水利署工業用水量來源統計（區域別） | [data.gov.tw/dataset/58691](https://data.gov.tw/dataset/58691)／`opendata.wra.gov.tw/api/v2/e197b9f7-…` | 免 | 200，民國 84–109 年（1995–2020），百萬立方公尺；僅審核通過列並以（年，區域）去重（上游有整列重複） | `GET /api/trend` |
| 水利署各項農業用水統計（區域別） | [data.gov.tw/dataset/58698](https://data.gov.tw/dataset/58698)／`opendata.wra.gov.tw/api/v2/55bd8e78-…` | 免 | 200，民國 87–109 年（1998–2020）灌溉／養殖／畜牧，百萬立方公尺；僅審核通過列 | `GET /api/trend` |
| 水利署生活用水量統計 | [data.gov.tw/dataset/58694](https://data.gov.tw/dataset/58694) | 免 | 可存取但**未串接**：縣市代碼列重複（如民國 109 年同代碼兩列且缺縣市）、最新審核通過至民國 109 年，品質不足以彙總；生活用水改用 8316 自來水部分並標示範圍 | — |
| 縣市主管機關核發之水權 | — | — | **未串接**：36696 範圍僅中央主管機關核准之有效水權，未找到涵蓋地方核發水權之免金鑰彙總資料集 | — |

上游資料由服務端快取 6 小時（月／年資料）；抓取失敗回舊快取並標示 `stale`。

### 單位與範圍判讀（重要）

- 水權月引用水量：詮釋資料標示「立方公尺/秒」，但數值量級為每月水量（例：5,184,000 = 2 m³/s × 30 天秒數），年加總量級亦與水利統計年報登記引用水量一致，故以「立方公尺/月」加總為年登記量。
- 登記引用水量 ≠ 實際耗水量：水力用水多為發電後回流之非耗水性引用，農業水權量亦為核准上限而非實際引水量，請勿與各標的實際用水量直接相加比較。
- 三條趨勢序列範圍不同，不可相加為全國總用水：農業／工業為各標的用水統計（至 2020 年）；生活為自來水生活用水（不含自行取水與簡易自來水，至 2025 年）。

## 功能

- 總覽：水權件數、年登記引用水量、農業／工業／生活最新值、標的別堆疊條圖與趨勢折線圖
- 水權彙總：依縣市／水系（流域）／標的／狀照類別彙總件數與登記量，標的與狀照篩選、各月登記量、占比表
- 用水趨勢：農業（灌溉／養殖／畜牧）、工業（自來水／自行取水）、自來水生活三序列，年增減、CAGR、最小平方趨勢斜率，區域別最新年度表
- 縣市生活用水：年度切換、縣市用水量條圖、供水人口與每人每日生活用水量
- CSV 下載：水權彙總（縣市／水系／標的／狀照）、趨勢、縣市生活用水（UTF-8 BOM，含來源註記列）
- CSV 匯入彙總：使用者 CSV 依縣市／流域／標的／年份彙總（含年增減與 CAGR）；民國年自動換算；個資欄位（姓名、權利人、身分證、電話、地址、email 等）匯入時即捨棄，不儲存、不回傳其值
- 資料來源頁：串接狀態、上游筆數、未串接原因

## 語言切換

頁首有 **繁中 / EN** 按鈕，可即時切換繁體中文/English：介面字串、圖表、表格與動態摘要雙語，偏好存 localStorage（`taiwan-water-use-lang`）。縣市、水系等專有名詞維持原文，標的／狀照／區域名稱有英文對照。

## REST API

```text
GET  /api/health
GET  /api/sources                                            # 來源與串接狀態
GET  /api/water-rights?group=county|basin|purpose|license   # 水權彙總（可加 county/purpose/license 篩選）
GET  /api/trend                                              # 農業/工業/自來水生活趨勢（百萬立方公尺/年）
GET  /api/county-domestic?year=2025                          # 縣市別自來水生活用水
GET  /api/export.csv?dataset=water-rights-county|water-rights-basin|water-rights-purpose|water-rights-license|trend|county-domestic
POST /api/import  {"csv":"year,county,purpose,volume_m3\n2025,<縣市名稱>,農業用水,1000\n"}
```

範例：[`examples/python.py`](examples/python.py)（Python 標準函式庫）。

## 建置與執行

需求：Rust toolchain、系統 `curl`（上游抓取以 curl 子程序進行，免額外 HTTP 相依）。

```bash
cargo build --release
./target/release/taiwan-water-use
# 開啟 http://127.0.0.1:8906（PORT 環境變數可改埠，預設綁 127.0.0.1:8906）
cargo test
```

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-water-use.socket`
常駐監聽 `127.0.0.1:8906`，第一個連線進來才喚醒 `taiwan-water-use.service`
（systemd 以 fd 3 傳入 listening socket，程式偵測 `LISTEN_FDS` 後接手）；
閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600，設 0 停用）程式自行
以 exit 0 結束（`Restart=on-failure` 不會重啟），socket 仍在，下次連線
再喚醒。直接執行 binary（無 `LISTEN_FDS`）則照常自行 bind。

unit 範例在 [`systemd/`](systemd/)：

```bash
cp systemd/taiwan-water-use.service systemd/taiwan-water-use.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-water-use.service   # service 不要 enable
systemctl --user enable --now taiwan-water-use.socket     # 只 enable socket
curl http://127.0.0.1:8906/                   # 首次連線喚醒
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；以 `cargo build --release --no-default-features` 可改回系統分配器。小型服務建議設定環境變數 `MIMALLOC_ARENA_EAGER_COMMIT=0` 與 `MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（systemd unit 已設定）。

## 台灣水資源開放系列

| 埠 | 專案 | 說明 |
|---|---|---|
| 8888 | [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | 桃園災害影響評估 |
| 8901 | [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | 台灣即時水情 API 整合 SDK |
| 8902 | [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | 台灣降雨頻率／IDF 工具 |
| 8903 | [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | 台灣水質指標 RPI/CTSI 計算 |
| 8904 | [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | 台灣一維水理檢核工具 |
| 8905 | [taiwan-outflow-check](https://github.com/thorughbred78ai-svg/taiwan-outflow-check) | 台灣開發出流檢核工具 |
| 8906 | **taiwan-water-use（本專案）** | 台灣水權與用水統計 |
| 8909 | [taiwan-disaster-dispatch](https://github.com/thorughbred78ai-svg/taiwan-disaster-dispatch) | 台灣災害統一調度媒合平台 |

## 限制

- 水權僅中央主管機關核准之有效水權（月快照），不含縣市核發者；快照月份以資料集 `statisticsyear/month` 為準
- 登記引用水量為核准量而非實際耗水量；水力用水以非耗水性引用為主
- 農業／工業用水統計資料至 2020 年（民國 109 年），其後年度未見於該開放資料集；工業用水統計方法於 2020 年後調整，年報最新總量未找到可機器讀取之公開資料集，未內建假造
- 生活用水為自來水部分，不含自行取水、簡易自來水；上游個別年度縣市名有亂碼（南投縣），本服務已正規化
- 資料著作權歸原提供機關所有；本工具僅供統計查詢參考，行政決策請以主管機關最新公告為準並經專業判斷

## Telegram 查詢與推播範例

[`telegram/`](telegram/) 提供標準函式庫 Python Bot 範例：`/sources`、`/rights`、`/trend`、`/domestic` 指令查詢、`/status` 狀態查詢與訂閱變更推播（snapshot 去重）。token 只走環境變數、chat id 白名單，詳見 [telegram/README.md](telegram/README.md)。

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-water-use)](https://github.com/thorughbred78ai-svg/taiwan-water-use/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-water-use.git && cd taiwan-water-use && cargo run --release`, then open <http://127.0.0.1:8906>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-water-use/releases).

Creator: HHHuang. License: MIT OR Apache-2.0 (see LICENSE). Taiwan Water Open Series #8.

A single Rust axum service aggregating key-free WRA (Water Resources Agency, Taiwan) open data: effective water rights approved by the central authority (record counts and registered channeled volume by county, basin, purpose and license class), agriculture/industry/domestic water-use trends, and tap-water domestic use by county, with CSV export and user CSV import aggregation. Aggregates only; holder personal data is never shown, and personal columns in imported CSVs are dropped on import.

## Data sources (verified live)

Verified on 2026-12-25; only key-free sources of sufficient quality are integrated. Non-integrated sources are labelled with reasons; nothing is fabricated:

| Source | Upstream | Key | Verified result (2026-12-25) | This service |
|---|---|---|---|---|
| Water rights statistics (central authority, effective rights) | [data.gov.tw/dataset/36696](https://data.gov.tw/dataset/36696) / `opendata.wra.gov.tw/api/v2/03be73eb-…` | None | 200, 2026-10 monthly snapshot, 2,045 records (1,721 water right licenses / 324 temporary use), 19 counties, 22 basin systems; annual registered volume sums to about 101.46 B m3 (incl. 81.96 B m3 non-consumptive hydropower) | `GET /api/water-rights` |
| Tap-water domestic consumption by county | [data.gov.tw/dataset/8316](https://data.gov.tw/dataset/8316) / `opendata.wra.gov.tw/api/v2/76249361-…` | None | 200, 2008-2025, 22 counties per year; 2025 total about 2.38 B m3 | `GET /api/county-domestic` |
| WRA industrial water use by source and region | [data.gov.tw/dataset/58691](https://data.gov.tw/dataset/58691) / `opendata.wra.gov.tw/api/v2/e197b9f7-…` | None | 200, ROC 84-109 (1995-2020), million m3; approved rows only, deduplicated by (year, region) because upstream repeats some rows verbatim | `GET /api/trend` |
| WRA agricultural water use by item and region | [data.gov.tw/dataset/58698](https://data.gov.tw/dataset/58698) / `opendata.wra.gov.tw/api/v2/55bd8e78-…` | None | 200, ROC 87-109 (1998-2020) irrigation/aquaculture/livestock, million m3; approved rows only | `GET /api/trend` |
| WRA domestic water use statistics | [data.gov.tw/dataset/58694](https://data.gov.tw/dataset/58694) | None | Reachable but **not integrated**: duplicated county-code rows (e.g. ROC 109, with missing counties) and approved data only through ROC 109; domestic use uses dataset 8316 (tap-water portion, scope labelled) instead | — |
| County-issued water rights | — | — | **Not integrated**: dataset 36696 covers central-authority rights only, and no key-free aggregate dataset covering county-issued rights was found | — |

Upstream responses are cached server-side for 6 hours (monthly/yearly data); on fetch failure the stale cache is returned and marked `stale`.

### Units and scope (important)

- Monthly channeled volume: the metadata labels the unit "m3/s", but the magnitudes are monthly volumes (e.g. 5,184,000 = 2 m3/s x seconds in 30 days), and the annual sum matches the registered-volume magnitude in the WRA statistical yearbook, so values are summed as m3/month into an annual registered volume.
- Registered volume is not actual consumption: hydropower is mostly non-consumptive (returned after generation), and agricultural rights are approved caps rather than actual diversions. Do not sum registered rights with sector consumption.
- The three trend series have different scopes and must not be summed into a national total: agriculture/industry are sector statistics (through 2020); domestic is tap-water domestic use only (excludes self-intake and simple tap systems, through 2025).

## Features

- Overview: water-right record count, annual registered volume, latest agriculture/industry/domestic values, purpose stacked bars and trend line chart
- Water rights: aggregates by county / basin (stream system) / purpose / license class with counts and registered volume, purpose and license filters, monthly profile, share table
- Use trends: agriculture (irrigation/aquaculture/livestock), industry (tap water/self-intake) and tap-water domestic series with YoY, CAGR and least-squares trend slope, plus latest-year region tables
- County domestic: year switcher, county consumption bars, population served and per-person daily domestic use
- CSV export: water-rights aggregates (county/basin/purpose/license), trends, county domestic (UTF-8 BOM with source note rows)
- CSV import aggregation: aggregate your CSV by county/basin/purpose/year (with YoY and CAGR); ROC years are converted; personal columns (name, holder, national id, phone, address, email, etc.) are dropped on import and their values are neither stored nor returned
- Sources page: integration status, upstream row counts, reasons for non-integration

## Language switching

The **繁中 / EN** button in the header switches Traditional Chinese / English instantly: UI strings, charts, tables and dynamic summaries are bilingual, and the preference is stored in localStorage (`taiwan-water-use-lang`). Proper names (counties, basin systems) stay in the original language; purpose/license/region names have English equivalents.

## REST API

```text
GET  /api/health
GET  /api/sources                                            # sources and integration status
GET  /api/water-rights?group=county|basin|purpose|license   # rights aggregates (optional county/purpose/license filters)
GET  /api/trend                                              # agriculture/industry/tap-domestic trends (million m3/year)
GET  /api/county-domestic?year=2025                          # tap-water domestic use by county
GET  /api/export.csv?dataset=water-rights-county|water-rights-basin|water-rights-purpose|water-rights-license|trend|county-domestic
POST /api/import  {"csv":"year,county,purpose,volume_m3\n2025,Taoyuan,Agriculture,1000\n"}
```

Example: [`examples/python.py`](examples/python.py) (Python standard library).

## Build and run

Requirements: Rust toolchain and system `curl` (upstream fetching shells out to curl, avoiding extra HTTP dependencies).

```bash
cargo build --release
./target/release/taiwan-water-use
# Open http://127.0.0.1:8906 (PORT env var changes the port; binds 127.0.0.1:8906 by default)
cargo test
```

## systemd socket activation (idle auto-stop)

The program supports systemd socket activation with no extra dependencies:
`taiwan-water-use.socket` listens on `127.0.0.1:8906` and wakes
`taiwan-water-use.service` on the first connection (systemd passes the
listening socket as fd 3; the program detects `LISTEN_FDS` and takes over).
After `IDLE_TIMEOUT_SECS` idle seconds (600 in the service unit, 0 disables)
the program exits with code 0 (`Restart=on-failure` does not restart it);
the socket stays and the next connection wakes it again. Running the binary
directly (no `LISTEN_FDS`) binds the port itself as usual.

Example units are in [`systemd/`](systemd/):

```bash
cp systemd/taiwan-water-use.service systemd/taiwan-water-use.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-water-use.service   # do not enable the service
systemctl --user enable --now taiwan-water-use.socket     # enable only the socket
curl http://127.0.0.1:8906/                   # first connection wakes it
```

## Memory allocator

The global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, on by default); build with `cargo build --release --no-default-features` to use the system allocator. For small services, `MIMALLOC_ARENA_EAGER_COMMIT=0` and `MIMALLOC_PURGE_DELAY=0` reduce idle RSS (already set in the systemd unit).

## Taiwan Water Open Series

| Port | Project | Description |
|---|---|---|
| 8888 | [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | Taoyuan disaster impact assessment |
| 8901 | [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | Taiwan realtime water data API integration SDK |
| 8902 | [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | Taiwan rainfall frequency / IDF tool |
| 8903 | [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | Taiwan water quality RPI/CTSI calculator |
| 8904 | [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | Taiwan 1D hydraulics check tool |
| 8905 | [taiwan-outflow-check](https://github.com/thorughbred78ai-svg/taiwan-outflow-check) | Taiwan outflow-control check tool |
| 8906 | **taiwan-water-use (this project)** | Taiwan water rights & water use statistics |
| 8909 | [taiwan-disaster-dispatch](https://github.com/thorughbred78ai-svg/taiwan-disaster-dispatch) | Taiwan disaster unified dispatch and matching platform |

## Limitations

- Water rights cover effective rights approved by the central authority only (monthly snapshot), excluding county-issued rights; the snapshot month follows the dataset `statisticsyear/month`
- Registered channeled volume is an approved cap, not actual consumption; hydropower is mostly non-consumptive
- Agriculture/industry sector statistics run through 2020 (ROC 109) in these open datasets; the industrial estimation method changed after 2020, and no machine-readable public dataset with the latest yearbook totals was found, so none is fabricated or embedded
- Domestic use is the tap-water portion only (excludes self-intake and simple tap systems); upstream mojibake in one county name in some years is normalized
- Data copyright belongs to the providing agencies. This tool is for statistical reference only; administrative decisions must follow the latest official announcements and professional judgment

## Telegram query & push example

[`telegram/`](telegram/) contains a standard-library Python bot example: `/sources`, `/rights`, `/trend`, `/domestic` queries, `/status`, plus subscription change pushes (snapshot de-duplication). Token via environment only, chat-ID allow-list; see [telegram/README.md](telegram/README.md).

<!-- related-projects -->
## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）


## AI Agent / Skill / MCP

AI Agent 使用說明見 [SKILL.md](SKILL.md)（用途、觸發時機、端點表、curl 範例、限制與安全）；完整 API 說明見 [docs/API.md](docs/API.md)；MCP 調用方式（本 repo 未內建 MCP server，以 HTTP 呼叫或通用 wrapper 映射）見 [mcp/README.md](mcp/README.md)。服務本機位址 `http://127.0.0.1:8906`，呼叫前先 `curl http://127.0.0.1:8906/api/health`。

For AI agents: see [SKILL.md](SKILL.md), [docs/API.md](docs/API.md), and [mcp/README.md](mcp/README.md) (no built-in MCP server; call the local HTTP API at `http://127.0.0.1:8906` or map it with a generic wrapper).

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

---

## Offline behaviour / 離線行為

- 繁體中文：本機服務與內嵌 UI 可離線開啟，但上游資料查詢需連線至官方來源（部分來源另需 API 金鑰）；斷網或來源失敗時資料無法更新、可能缺漏或過期，不得視為即時狀態或安全結論（無法判讀不等於安全）。本套未提供 service worker 離線快取。
- English: The local service and embedded UI open offline, but upstream data queries require reaching the official sources (some also need an API key); when the network or a source fails the data cannot update and may be missing or stale — never treat it as live state or a safety conclusion (cannot-judge is not safe). No service-worker offline cache is provided.

## Batch A flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套為 GIS 相關，PMTiles 單檔圖磚尚未整合，明示 cannot_judge 不假造，既有圖層維持原狀。
- 離線行為：本機服務（127.0.0.1:8906）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png 存在，但為改版前擷取、本批未重拍，日夜主題外觀以實機為準（缺口如實）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。
