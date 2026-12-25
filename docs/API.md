# API 說明 / API Reference — taiwan-water-use

台灣水權與用水統計 / Taiwan Water Rights & Water Use Statistics · Creator: HHHuang · MIT

Base URL: `http://127.0.0.1:8906`（僅綁 127.0.0.1、無登入、無需 Authorization header；個別端點的金鑰需求見下表與限制）

彙總水利署免金鑰開放資料：中央主管機關有效水權、農業/工業/自來水生活用水趨勢、縣市別生活用水、CSV下載與使用者CSV匯入彙總；只呈現彙總、不呈現水權人個資。Aggregates only, no personal data.

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8906
curl http://127.0.0.1:8906/api/health
```

環境變數 / Environment: `PORT`（預設8906）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。需求：系統`curl`（上游抓取）；上游快取6小時。

## 端點 / Endpoints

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

## 輸入輸出 / Input & output

範例見`examples/python.py`。import的個資欄位（姓名/權利人/身分證/電話/地址/email）匯入即捨棄、不儲存不回傳。抓取失敗回舊快取標stale。

## 錯誤處理 / Errors

參數不合法時回 4xx 與 JSON 錯誤訊息（部分端點為中英雙語）；上游資料抓取失敗時，具快取的端點回舊快取並標示 `stale`，無快取時回 502 類錯誤。Agent 應把錯誤原文與狀態碼回報使用者，不要以猜測值替代。On error, report the status code and message verbatim; do not substitute guessed values.

## 限制與安全 / Limitations & safety

- 水權範圍僅中央主管機關核准之有效水權，地方核發未涵蓋；登記引用水量≠實際耗水量（水力多為非耗水回流），勿與實際用水量直接相加比較。
- 三條趨勢序列範圍/年份不同（農業/工業至2020、生活為自來水至2025），不可相加為全國總用水。
- 月引用水量詮釋資料單位標示與量級不符，本服務以立方公尺/月加總（見README判讀說明）。

- 僅綁127.0.0.1、免金鑰。Agent引用數字須附範圍與年份，並提醒登記量與實際耗水量之別；勿要求或呈現水權人個資。
- 金鑰/token 不得寫入 repo 或文件；範例一律佔位符。Never write keys/tokens into the repo or docs.
