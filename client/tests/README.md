# Client 播放時間與測試

## 技能指示器

[原版截圖和實測對照](aim-compare.jpg)　·　[阿璃 Q](aim-ahri.jpg)　·　[達瑞斯 E](aim-cone.jpg)　·　[拉克絲 E](aim-lux.jpg)　·　[艾希 W](aim-ashe.jpg)

按住已學會的 Q、W、E 或 R 瞄準，放開施放。右鍵或 Esc 取消一般瞄準。菲艾 Q 在按下時開始蓄力，右鍵點擊場地或小地圖仍可移動，放開 Q 才出拳。按住超過 4 秒會自動取消並進入冷卻。滑鼠移到技能圖示可查看射程。Ctrl 加技能鍵升級，Shift 加技能鍵保留左鍵確認模式。

`pack_indicators.py` 從本機 Global.wad.client 匯出七張共用貼圖，並讀取 15 位英雄的技能顯示資料。顯示半徑和寬度不改變命中判定。直線、扇形與圓形使用共用素材，個別技能的特殊外觀可能有差異。無範圍的自身增益不額外畫圈。

全圖直線技能依 `useGlobalLineIndicator` 選用獨立的起點和目標箭頭。游標距離不超過 500 單位時只在角色腳下畫目標箭頭。超過時，在角色腳下畫起點箭頭，從游標位置再向前畫目標箭頭。實測圖見艾希 R [近](aim-ashe-r-near.jpg)／[遠](aim-ashe-r-far.jpg) 和伊澤瑞爾 R [近](aim-ezreal-r-near.jpg)／[遠](aim-ezreal-r-far.jpg)。

從 engine 執行 `.\.venv\Scripts\python.exe -B -X utf8 client/tests/indicator_browser.py`，加入 `--write` 可更新練習場截圖。HUD、Tab 和技能指示器測試共用 `DISPLAY_SIZES`，固定使用 1920×1080、2560×1440、3840×2160。

在 Engine 目錄執行 `node --test client/tests/turret-bar.test.cjs` 可驗證外塔分隔線與血量顯示。執行 `.\.venv\Scripts\python.exe -B client/tests/hud_browser.py` 可測試 HUD、回城、隊伍擊殺與復活倒數。

一般遊玩以 1.1 Tick 為播放緩衝目標。封包送達時間波動超過既有餘量時，顯示時鐘逐步增加最多半個 Tick 的緩衝，送達穩定後逐步釋放。用 `node reference/interpolation.cjs` 檢查延遲封包下的 60 與 144 FPS 播放。時間測量工具為 `buffer_60hz.py` 與 `path_buffer_60hz.py`。

[15 位英雄的普攻與尾兵](world/index.html#attacks)　·　[防禦塔與河道實測](world/index.html)　·　[音效來源、判定與重測方式](WORLD.md)

[虛空幼蟲與攻塔小蟲](world/index.html#grub)　·　[76 件物品與 3 個飾品](world/items.png)

[原十位的 50 招試聽](roster/index.html#ahri-Q)　·　[新增五位的 25 招試聽](../ready-five/index.html#nasus-Q)　·　[原廠 WEM 解碼、效能和測試](SKILL_AUDIO.md)

納瑟斯、阿姆姆、卡薩丁、布里茨、維迦已加入正式名錄，可用 [五人離線練習場](../ready-five/arena.html)、[25 招對照室](../ready-five/index.html) 和 [逐招驗收紀錄](FIVE_READY.md) 核對。

十位英雄的 P、Q、W、E、R 請看 [技能對照室](roster/index.html) 和 [逐招評估與重測方式](ROSTER_REVIEW.md)。達瑞斯、伊澤瑞爾、魔甘娜與菲艾已改用本機原皮模型、動作與技能圖示。以下各階段的量測保留當時的條件。

阿璃 Q、E 和拉克絲 Q、W、E 的 [原皮畫面對照、影片與測試](P4-skin0.md) 包含兩段阿璃 Q 和分離的命中、護盾與落地效果。

進場流程、模型快取、共用特效與舊版飛行物基線請見 [P3.5–P4.4 初版紀錄](P4.md)。

五位英雄的選片、轉場、載入及效能驗證請見 [P3 原皮角色動畫驗收](P3.md)。下方保留 P0–P2 的基線資料。

遊戲每 Tick 33 ms。瀏覽器單局、練習模式和原生前台的插值緩衝目標為 **1.1 Tick（36.3 ms）**，原生觀戰維持 **8 Tick**。檔案回放沿用原本的倍速緩衝，1 倍速為 1.25 Tick。

## 從收包到畫面

```text
最新 Frame ──→ app.js 送單、連線管理
    │
    └──→ RiftMotion.add  保留近期樣本和待播事件
                 │
         RiftMotion.time  每次繪製只呼叫一次
                 │
            DisplayTick
                 ├──→ view.js         位置、點選、飛行物、區域、迷霧
                 ├──→ models.js       骨架、前搖、持續動作、受擊提亮
                 ├──→ 旋轉動作與特效
                 ├──→ hud.js          血量、小地圖、計分、播報
                 └──→ audio.js        戰鬥音效觸發
```

- 角色位置在同一物件的兩份已知樣本間插值，遇到識別碼代次改變、死亡或大幅位移時不跨接。血量、護盾、分數等取已到時的樣本。確認死亡時以死亡事件為準。失去視野時立即隱藏敵人。
- 起手看 `Basic` 與 `windup`，出手看 `BasicRelease`。近戰亮痕只在確認出手後出現。正傷害 `Hit` 觸發約 80 ms 的受擊提亮。攻擊者可以移動取消收招，已發射的投射物仍跟著畫面樣本播放。
- 未提供投射物唯一 ID。只有施放者、目標、類型和位移都能可靠對應才插值。多發重疊時保留該時刻可見的清單。受擊事件也缺少唯一施法關聯，不推測是哪一箭或哪一招命中。
- 換局、換席位、回放跳轉或事件缺口會清理舊提示。切倍速保留待播事件。沒有新資料時停在最新已知時刻。右鍵送單、游標和點地提示維持即時。
- 模型沿用現有網格、貼圖和片段。英雄的骨架、動畫進度和受擊亮度各自獨立。蓋倫 E 的動作和範圍提示讀同一個開始 Tick，從視野中途加入時以首次看見的旋轉樣本起算。

## 如何重測

從 `engine` 目錄執行，使用既有的離線檔案。瀏覽器測試使用專案的 Python 環境、Playwright 和本機 Chrome。原生連線測試會啟動既有本機主機，短暫切換兩個觀戰世界，結束後關閉。

```powershell
node --test client/tests/*.test.cjs
node reference/interpolation.cjs
node reference/targeting.cjs
.\.venv\Scripts\python.exe -B -X utf8 client/tests/presentation_browser.py --watch --play --native --embedded --scenes --high-res
.\.venv\Scripts\python.exe -B -X utf8 client/tests/presentation_browser.py --bench
```

| 測試 | 核對項目 |
|---|---|
| Node | 60／144 FPS 時間取樣、真實 WASM 普攻、快照上限、漏包、重送、視野、死亡、音效暫停與清理 |
| `--watch` | 以 WASM 產生逐批狀態，控制觀戰收包與繪製時刻。收到 Tick 248 時，畫面 240 仍有箭。畫面 245 才出現受擊，血量等到樣本 248 才更新 |
| `--play` | 真實右鍵與 Worker 回覆、切席、暫停、版本不符提示、0.5× 到 16× 倍速以及回放摘要 |
| `--native` | 使用原生主機的本機連線檢查前台及唯讀觀戰、切局和樣本隔離 |
| `--embedded` | 省略選用的旋轉特效檔也能進場。共用 View 收到零時間差可暫停 |
| `--scenes --high-res` | 1080p、1440p、4K 各 16 個場景，含高攻速、取消、強化普攻、施法、尾兵、旋轉、回收與提亮的實際像素 |
| `--bench` | 獨立執行 1080p 十人團戰，以瀏覽器實際繪製時間量測，不覆寫時鐘 |

## 這次驗收

效能表記錄本機環境，包含另外開發的蓋倫 E 粒子。這套選用的粒子與素材未隨這次更新提交，單獨取用此版會沿用原有的範圍圈。

離線版本 `R002.A001.B0002`，規則雜湊 `3783fc297bd634cc0a70923e4c6ceac9003047e859df92eca09bd57683ae92dd`。使用 RTX 3070、Chrome 無頭模式、Teamfight、種子 7001，暖機 10 秒，再量測 60 秒模擬時間。

| 量測項目 | 改動前 | 更新後首測 | 最終版本複測 |
| --- | ---: | ---: | ---: |
| Tick 區間 | 304–2123 | 304–2123 | 304–2123 |
| 繪製幀數 | 3600 | 3601 | 3601 |
| 平均 FPS | 59.98 | 60.00 | 60.00 |
| P99 幀間隔（ms） | 16.8 | 16.8 | 16.8 |
| P99 提交間隔（ms） | 19.4 | 18.2 | 18.2 |
| 繪製耗時中位數（ms） | 1.70 | 1.70 | 1.70 |
| 每幀平均繪製次數 | 48.88 | 48.88 | 48.88 |
| 每幀最多繪製次數 | 61 | 61 | 61 |
| 快照數量峰值 | 5 | 5 | 5 |
| 漏事件 | 0 | 0 | 0 |

三次完整量測都使用同一份遊戲資料。這個瀏覽器環境約受限於 60 Hz，結果只能用來判斷在此條件下有沒有明顯退步。144 FPS 只驗證插值計算，1440p、4K 只驗證顯示正確性。音效確認的是播放呼叫時機，未量測實體喇叭延遲。

## 舊工具與發佈範圍

- `tools/attack_view.py` 在收到移動封包當下就要求前搖消失，停在 `stale attack pose`。新測試檢查畫面抵達這份移動樣本之前仍保留前搖，抵達後當幀切回走路。
- `tools/windup_view.py` 直接在收到第一份 E 姿勢時檢查片段，停在 `wrong clip E`。新測試檢查畫面抵達該樣本才切換，再逐 Tick 檢查 Q、E、R 播放進度。同一招的釋放與後到的施法姿勢共用動作，避免達瑞斯 Q 重播。
- 這次只動 `client/`。上述兩個舊工具保留原檔。模型、貼圖、特效資料、WASM、原生主機、規則、AI 和 `play/` 的內容均維持原樣。本機舊 `play/version.json` 的 `browser_files` 仍記錄舊 JS 雜湊，發佈驗證需等下一次重新打包。一般啟動會直接載入目前的 Client。
