# 用戶端資源

遊戲頁面及數值查詢從倉庫根目錄開啟。執行階段的資源路徑以這兩份 HTML 為基準，CSS 字型則以樣式表的目錄為基準。

| 位置 | 來源與用途 |
| --- | --- |
| `assets/maps/scene/` | 17 個地圖分塊和場景索引，包含地形、貼圖與建築 |
| `assets/maps/` | 地圖布局、16 個營地資料、`rift-nav.bin/json` 導航與高度網格，以及 `rift-minimap.webp` 小地圖。地圖資料版本 16.18.8175716 |
| [champion-display.json](assets/models/champion-display.json) | 每位英雄的 `model_scale` 控制對戰與選角模型大小。選角另乘 `preview_scale`，`preview_height` 設定預覽鏡頭瞄準高度。三者均不調整遊戲、選取或尋路半徑 |
| `assets/models/` | 打包器使用的 37 個 GLB 及可用的同名動畫資訊 |
| [assets/skin0/](assets/skin0/) | 達瑞斯、伊澤瑞爾、魔甘娜、菲艾的原皮 GLB 和來源紀錄。`models/` 內是同一份模型的離線壓縮包。`icons/` 補足 4 個頭像和 25 個技能圖示 |
| [assets/effects/](assets/effects/) | 按英雄載入的原皮粒子圖集、發射器曲線、網格與特效骨架。阿璃 Q、E 和拉克絲 Q、W、E 沿用各自的獨立包 |
| `assets/cursors/command.png` | 使用者指定的 [THTH 游標](https://www.rw-designer.com/cursor-detail/205494)，作者頁標示 Release to Public Domain。[原始 PNG](https://www.rw-designer.com/cursor-image/205494-48x48.png) 保留 95 × 95 透明畫布。以 80% 顯示為 76 × 76 CSS 像素，箭尖熱點由 (47, 47) 縮放至 (38, 38) |
| `assets/cursors/command.svg`、`attack.svg` | 本專案繪製的備用移動箭頭與攻擊劍，熱點均為 (2, 2) |
| `assets/icons/`、`assets/fonts/`、`assets/audio/` | 圖示、樣式表使用的字型及音效清單引用的 WAV |
| `terrain.js`、`landscape.js` | 本機地形取樣及 Three.js 場景載入 |
| `controller.js`、`player-input.js` | 本機規則控制器和 2D 玩家輸入轉換。以隊伍可見資訊操作空缺席位 |
| `vendor/typescript-release.json`、`vendor/three-release.json` | 打包 Three.js 附加模組的版本與完整性檢查值 |
| `vendor/three.cjs` | Three.js 核心及[授權](vendor/LICENSE.three.txt)，附加載入器版本由 `three-release.json` 固定 |

頭像為 128 × 128 PNG，技能和裝備為 64 × 64 PNG。英雄、被動與 QWER 圖示對應在 [hud.js](hud.js)，裝備檔名沿用物品編號。十位英雄與 50 招的圖示已與本機安裝檔核對。31 張既有圖的像素相同，其餘 29 張直接讀取原皮 PNG。所有對應路徑與來源雜湊記在 [圖示索引](assets/skin0/icons.json)。裝備和飾品未更動。

達瑞斯、菲艾、伊澤瑞爾和魔甘娜原先的頂點上色模型仍留在打包器使用的目錄。對戰與預覽由 [models.js](models.js) 選用 `assets/skin0/models/`。其餘六位沿用既有原皮 GLB。更新這四份原皮與粒子包時，請依 [十位英雄的原皮技能對照](tests/ROSTER_REVIEW.md) 的重建步驟操作。變更視窗解析度不需要重建角色或材質。

原始參考專案為 [Sir-Teo/web-lol](https://github.com/Sir-Teo/web-lol)，地圖版本為 `16.18.8175716`。檔案來自使用者提供的工作區。遊戲素材及原始碼的權利歸各自權利人所有。若要公開發佈，請先確認各項授權。

`play/` 是本機衍生輸出。`tools/package.py` 從本機網格取出高度資料與建築位置，產生 `play/terrain.js`。瀏覽器僅做地形取樣和座標投影，尋路、碰撞和視野由 Rust 模擬。執行 `.\run.ps1 package` 後，`tools/verify_content.py` 可核對載入路徑、素材、規則表與執行檔。歷史報告的控制器及工具指紋屬於當時的版本。
