---
name: taiwan-water-use
description: "Aggregates Taiwan central-authority water-rights statistics by county/basin/purpose/license and agriculture/industry/domestic water-use trends from WRA open data, with CSV export/import. 使用者問台灣水權件數/登記引用水量（縣市/水系/標的別）、農業/工業/生活用水歷年趨勢、縣市生活用水量，或要匯出/匯入用水CSV彙總時。Use for Taiwan water-rights aggregates and sector water-use trends."
---

# 台灣水權與用水統計（taiwan-water-use）

**Taiwan Water Rights & Water Use Statistics** · Creator: HHHuang · License: MIT · Repo: https://github.com/thorughbred78ai-svg/taiwan-water-use

## 用途與觸發時機 / Purpose & when to use

彙總水利署免金鑰開放資料：中央主管機關有效水權、農業/工業/自來水生活用水趨勢、縣市別生活用水、CSV下載與使用者CSV匯入彙總；只呈現彙總、不呈現水權人個資。Aggregates only, no personal data.

觸發：使用者問台灣水權件數/登記引用水量（縣市/水系/標的別）、農業/工業/生活用水歷年趨勢、縣市生活用水量，或要匯出/匯入用水CSV彙總時。Use for Taiwan water-rights aggregates and sector water-use trends.

## 安裝與啟動 / Install & run

```bash
git clone https://github.com/thorughbred78ai-svg/taiwan-water-use.git
cd taiwan-water-use
cargo run --release   # http://127.0.0.1:8906
# 或下載 GitHub Releases 的 Linux x86_64 binary 直接執行（若該 repo 有 release）
curl http://127.0.0.1:8906/api/health   # 先確認服務已啟動
```

環境變數 / Environment: `PORT`（預設8906）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。需求：系統`curl`（上游抓取）；上游快取6小時。

服務僅綁 `127.0.0.1:8906`、無登入。Agent 呼叫前先打健康檢查；連不上時先啟動服務（或確認 socket activation），不要假造結果。The service binds localhost only; health-check before calling and never fabricate results if it is down.

## API 端點 / API endpoints

完整說明見 [docs/API.md](docs/API.md)；MCP 包裝方式見 [mcp/README.md](mcp/README.md)（本 repo 未內建 MCP server，以 HTTP 呼叫為準）。

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 網頁介面 Web UI | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON |
| GET | `/api/sources` | 來源與串接/未串接狀態 | - | JSON |
| GET | `/api/water-rights?group=county\|basin\|purpose\|license&county=&purpose=&license=` | 水權彙總 | group分組+選填篩選 | JSON件數與年登記引用水量彙總 |
| GET | `/api/trend` | 農業/工業/自來水生活趨勢 | - | JSON三序列（百萬立方公尺/年，含年增減/CAGR/斜率） |
| GET | `/api/county-domestic?year=` | 縣市別自來水生活用水 | year西元年（資料2008-2025） | JSON縣市用水量/供水人口/每人每日用水量 |
| GET | `/api/export.csv?dataset=&year=` | CSV下載 | dataset: water-rights-county\|water-rights-basin\|water-rights-purpose\|water-rights-license\|trend\|county-domestic | text/csv（UTF-8 BOM，含來源註記列） |
| POST | `/api/import` | 使用者CSV匯入彙總 | `{"csv":"year,county,purpose,volume_m3\n2025,桃園市,農業用水,1000\n"}`（民國年自動換算） | JSON依縣市/流域/標的/年份彙總+年增減/CAGR |

## curl 範例 / Examples

```bash
curl http://127.0.0.1:8906/api/health
curl 'http://127.0.0.1:8906/api/water-rights?group=county'
curl 'http://127.0.0.1:8906/api/county-domestic?year=2025'
curl -X POST http://127.0.0.1:8906/api/import -H 'content-type: application/json' -d '{"csv":"year,county,purpose,volume_m3\n2025,桃園市,農業用水,1000\n"}'
```

## 輸入輸出 / Input & output notes

範例見`examples/python.py`。import的個資欄位（姓名/權利人/身分證/電話/地址/email）匯入即捨棄、不儲存不回傳。抓取失敗回舊快取標stale。

## 限制 / Limitations

- 水權範圍僅中央主管機關核准之有效水權，地方核發未涵蓋；登記引用水量≠實際耗水量（水力多為非耗水回流），勿與實際用水量直接相加比較。
- 三條趨勢序列範圍/年份不同（農業/工業至2020、生活為自來水至2025），不可相加為全國總用水。
- 月引用水量詮釋資料單位標示與量級不符，本服務以立方公尺/月加總（見README判讀說明）。

## 安全 / Safety

僅綁127.0.0.1、免金鑰。Agent引用數字須附範圍與年份，並提醒登記量與實際耗水量之別；勿要求或呈現水權人個資。

- 不要把任何金鑰/token 寫入本檔、README、程式碼或 commit；需要金鑰時用環境變數或單次請求帶入，範例一律佔位符。Never commit keys/tokens; use environment variables or per-request fields with placeholders in docs.
- 本工具為輔助參考，AI 產出須經使用者專業判斷，不得作為行政處分/正式判定之唯一依據。AI output requires professional human judgment and must not be the sole basis for official decisions.

## 雙語摘要 / Bilingual summary

- 繁體中文：台灣水權與用水統計，本機 Rust axum 服務（`http://127.0.0.1:8906`），端點與限制如上表；先健康檢查、再呼叫、結果附限制說明。
- English: Taiwan Water Rights & Water Use Statistics, a local Rust axum service at `http://127.0.0.1:8906`. Health-check first, call the endpoints above, and report results together with the stated limitations.
