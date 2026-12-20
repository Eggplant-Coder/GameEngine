# 用戶端資源

遊戲頁面及數值查詢從倉庫根目錄開啟。執行階段的資源路徑以這兩份 HTML 為基準，CSS 字型則以樣式表的目錄為基準。

| 位置 | 來源與用途 |
| --- | --- |
| `assets/maps/scene/` | 舊工作區已打包的 Web-LOL 地圖，含 17 個分塊、場景索引、導航和小地圖 |
| `assets/maps/` | Web-LOL 的 `rift-layout.json` 與 `rift-nav.bin/json`。Rust 建置及參考測試直接讀取 |
| `assets/models/` | 打包器使用的 37 個 GLB 及可用的同名動畫資訊 |
| `assets/cursors/command.png` | 使用者指定的 [THTH 游標](https://www.rw-designer.com/cursor-detail/205494)，作者頁標示 Release to Public Domain。[原始 PNG](https://www.rw-designer.com/cursor-image/205494-48x48.png) 保留 95 × 95 透明畫布。以 80% 顯示為 76 × 76 CSS 像素，箭尖熱點由 (47, 47) 縮放至 (38, 38) |
| `assets/cursors/command.svg`、`attack.svg` | 本專案繪製的備用移動箭頭與攻擊劍，熱點均為 (2, 2) |
| `assets/icons/`、`assets/fonts/`、`assets/audio/` | 圖示、樣式表使用的字型及音效清單引用的 WAV |
| `terrain.js`、`landscape.js` | 本機地形取樣及 Three.js 場景載入 |
| `vendor/web-lol/` | 專案提供的 Web-LOL 原始模組子集及套件鎖檔。用於既有控制器轉接、匯入營地與參考測試 |
| `vendor/three.cjs` | Three.js 核心及[授權](vendor/LICENSE.three.txt)，附加載入器版本由 `three-release.json` 固定 |

原始參考專案為 [Sir-Teo/web-lol](https://github.com/Sir-Teo/web-lol)，地圖版本為 `16.18.8175716`。檔案來自使用者提供的工作區。遊戲素材及原始碼的權利歸各自權利人所有。若要公開發佈，請先確認各項授權。

`play/` 是本機衍生輸出。執行 `.\run.ps1 release` 後，`tools/verify_content.py` 可核對載入路徑、模組、素材、規則表與執行檔。資源路徑搬移保留了先前的規則與控制器邏輯識別碼，舊路徑只作為雜湊標籤。歷史效能報告的執行檔和測試腳本指紋屬於當時的建置。
