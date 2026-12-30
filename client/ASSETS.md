# 用戶端資源

遊戲頁面及數值查詢從倉庫根目錄開啟。執行階段的資源路徑以這兩份 HTML 為基準，CSS 字型則以樣式表的目錄為基準。

| 位置 | 來源與用途 |
| --- | --- |
| [assets/audio/attacks/](assets/audio/attacks/) 和 [assets/audio/last-hit/](assets/audio/last-hit/) | 15 位英雄各自的普攻與命中音效，以及一份全英雄共用的尾兵金幣聲 |
| [assets/audio/skills/](assets/audio/skills/) | 十五位英雄的原皮技能 WEM、事件與來源。參見[解碼、時序與效能](tests/SKILL_AUDIO.md)、[原十位試聽](tests/roster/index.html#ahri-Q)與[新增五位試聽](ready-five/index.html#nasus-Q) |
| [assets/objectives/](assets/objectives/) 和 [assets/audio/world/](assets/audio/world/) | 防禦塔的瞄準與倒塌、河道野怪原皮模型、動畫和音效。詳見[場景驗證](tests/WORLD.md) |
| [assets/ready-five/](assets/ready-five/) | 五位候選英雄的原皮 GLB、壓縮副本、粒子包、圖示和來源紀錄。只在預驗頁載入 |
| [ready-five/](ready-five/index.html) | [練習場](ready-five/arena.html)使用獨立的 P3.3 練習包。對照室使用本機影片和實測影格，詳見[重建和驗收方式](tests/FIVE_READY.md) |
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

頭像為 128 × 128 PNG，技能和裝備為 64 × 64 PNG。英雄、被動與 QWER 圖示對應在 [hud.js](hud.js)，裝備檔名沿用物品編號。十位英雄與 50 招的圖示已與本機安裝檔核對。31 張既有圖的像素相同，其餘 29 張直接讀取原皮 PNG。所有對應路徑與來源雜湊記在 [英雄圖示索引](assets/skin0/icons.json)。

[76 件物品與 3 個飾品](tests/world/items.png)使用本機遊戲資料庫 `v1/items.json` 指向的原始 PNG。商店、合成欄、背包、計分板與數值頁共用同一套圖示。[物品圖示索引](assets/icons/items.json)逐項記錄名稱、來源路徑及 SHA-256。圖檔的來源名稱可能與物品編號不同，重建時請用 [restore_item_icons.py](tests/restore_item_icons.py) 依資料庫對應。

虛空幼蟲與攻塔小蟲各自使用 [SRU_Horde](assets/objectives/sru-voidgrub-base.json) 與 [SRU_Horde_Mini](assets/objectives/sru-voidmite-base.json) 的原皮、骨架和動作。對戰載入 `assets/objectives/models/` 的壓縮檔。原本用於打包的簡化模型仍留在 `assets/models/`。

達瑞斯、菲艾、伊澤瑞爾和魔甘娜原先的頂點上色模型仍留在打包器使用的目錄。對戰與預覽由 [models.js](models.js) 選用 `assets/skin0/models/`。其餘六位沿用既有原皮 GLB。更新這四份原皮與粒子包時，請依 [十位英雄的原皮技能對照](tests/ROSTER_REVIEW.md) 的重建步驟操作。變更視窗解析度不需要重建角色或材質。

原始參考專案為 [Sir-Teo/web-lol](https://github.com/Sir-Teo/web-lol)，地圖版本為 `16.18.8175716`。檔案來自使用者提供的工作區。遊戲素材及原始碼的權利歸各自權利人所有。若要公開發佈，請先確認各項授權。

`play/` 是本機衍生輸出。`tools/package.py` 從本機網格取出高度資料與建築位置，產生 `play/terrain.js`。瀏覽器僅做地形取樣和座標投影，尋路、碰撞和視野由 Rust 模擬。執行 `.\run.ps1 package` 後，`tools/verify_content.py` 可核對載入路徑、素材、規則表與執行檔。歷史報告的控制器及工具指紋屬於當時的版本。
