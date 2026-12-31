# MCP 調用說明 / MCP Invocation — taiwan-water-use

台灣水權與用水統計 / Taiwan Water Rights & Water Use Statistics · Creator: HHHuang · MIT

## 現況（誠實標示）/ Current state

**本 repo 未內建 MCP server**，也未發布 MCP 套件。服務本體是本機 HTTP（Rust axum，`http://127.0.0.1:8906`）；AI Agent 目前應直接以 HTTP/curl 呼叫（見 [../SKILL.md](../SKILL.md) 與 [../docs/API.md](../docs/API.md)）。若你的 MCP host 需要 tool 介面，可用任一通用 HTTP-to-MCP wrapper 把下表端點逐一映射為 tool；映射是呼叫端設定，不是本 repo 提供的程式。

**This repo does not ship an MCP server.** Call the local HTTP API directly, or map the endpoints below to tools with a generic HTTP-to-MCP wrapper on the caller side.

## 建議 tool 映射 / Suggested tool mapping

| Tool 名稱（建議） | 對應 HTTP | 用途 |
|---|---|---|
| `taiwan_water_use_get_api_health` | GET `/api/health` | 健康檢查 |
| `taiwan_water_use_get_api_sources` | GET `/api/sources` | 來源與串接/未串接狀態 |
| `taiwan_water_use_get_api_water_rights` | GET `/api/water-rights?group=county\|basin\|purpose\|license&county=&purpose=&license=` | 水權彙總 |
| `taiwan_water_use_get_api_trend` | GET `/api/trend` | 農業/工業/自來水生活趨勢 |
| `taiwan_water_use_get_api_county_domestic` | GET `/api/county-domestic?year=` | 縣市別自來水生活用水 |
| `taiwan_water_use_get_api_export_csv` | GET `/api/export.csv?dataset=&year=` | CSV下載 |
| `taiwan_water_use_post_api_import` | POST `/api/import` | 使用者CSV匯入彙總 |

## Wrapper 設定要點 / Wrapper configuration notes

- Base URL 固定 `http://127.0.0.1:8906`；先以 `GET /api/health` 健康檢查，服務未啟動時回報錯誤，不要回傳假造資料。
- Tool 的 input schema 直接採 [../docs/API.md](../docs/API.md) 表格的「輸入」欄；輸出原樣回傳 JSON/CSV/GeoJSON，錯誤時回傳 HTTP 狀態碼與錯誤訊息。
- 寫入型端點（POST/PUT）若有覆寫或持久化效果，wrapper 應標示為需確認操作，不要自動重試。
- 金鑰類參數（如有）只能由使用者當次提供或經環境變數注入 wrapper，**不得**寫入 wrapper 設定檔後 commit、不得寫入本 repo 任何檔案；文件與範例一律佔位符。
- 服務僅綁 127.0.0.1；wrapper 與服務應在同一台機器，不要為了遠端 MCP 把服務改綁公網位址。

## 直接呼叫範例 / Direct call examples

```bash
curl http://127.0.0.1:8906/api/health
curl 'http://127.0.0.1:8906/api/water-rights?group=county'
curl 'http://127.0.0.1:8906/api/county-domestic?year=2025'
curl -X POST http://127.0.0.1:8906/api/import -H 'content-type: application/json' -d '{"csv":"year,county,purpose,volume_m3\n2025,<縣市名稱>,農業用水,1000\n"}'
```

## 限制 / Limitations

- 水權範圍僅中央主管機關核准之有效水權，地方核發未涵蓋；登記引用水量≠實際耗水量（水力多為非耗水回流），勿與實際用水量直接相加比較。
- 三條趨勢序列範圍/年份不同（農業/工業至2020、生活為自來水至2025），不可相加為全國總用水。
- 月引用水量詮釋資料單位標示與量級不符，本服務以立方公尺/月加總（見README判讀說明）。
