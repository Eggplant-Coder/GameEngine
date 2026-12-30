# P3.4 版本驗收

**R005.A001.B0006** 將五位已通過 [P3.3](P3_3_REVIEW.md) 的英雄加入正式名錄。每場仍是十席、每 Tick 33 ms。一般對局由真人選一席，V2 控制其餘九席。練習模式關閉電腦玩家。

## 選角與資料

初次進入時十席都按位置抽選。先點兩側的席位，再選下方亮起的英雄。重新分隊會固定已選的席位與英雄。選中同路對手的英雄時，只有這兩席交換英雄。下路保留兩位，各隊必定各一位。

| 位置 | 可選英雄 | 新 ID | V2 策略重點 |
| --- | --- | --- | --- |
| 上路 | 蓋倫、達瑞斯、納瑟斯 | 10 · Nasus | [估算 Q 尾刀與優先砲車](../rule_based_ai/champions/nasus.js) |
| 打野 | 易大師、菲艾、阿姆姆 | 11 · Amumu | [依 W 實際範圍、接敵與魔力開關，Q 檢查阻擋](../rule_based_ai/champions/amumu.js) |
| 中路 | 阿璃、拉克絲、卡薩丁、維迦 | 12 · Kassadin、14 · Veigar | [R 保留退場魔力](../rule_based_ai/champions/kassadin.js) · [Q 只估算前兩個接觸，E 以邊緣攔截](../rule_based_ai/champions/veigar.js) |
| 下路 | 艾希、伊澤瑞爾 | 沿用 | 同路分配，不能跨路借用 |
| 輔助 | 雷歐娜、魔甘娜、布里茨 | 13 · Blitzcrank | [拉人前檢查隊友、首個碰撞與塔的威脅，近身可用 E 保護射手](../rule_based_ai/champions/blitzcrank.js) |

[分隊規則](../client/roster.js) 只限制一般對戰與練習選角。原生 Host 仍允許指定十席，兼容既有的換路與同英雄交互測試。瀏覽器 `?teams=paired` 和 Python 的 `roster="paired"` 保留預設十人同路換邊。回放直接使用錄製的陣容與命令。

- [正式技能](../content/abilities.json) 從 50 欄增至 75 欄。五套定義從候選表移入，沿用既有數值與行為。剩下七份草案共 35 欄，另有卡瑪尚缺完整技能稿。詳見 [V3 支援矩陣](V3_SUPPORT.md)。
- [一般練習](../峽谷對戰.html) 從一級開始。[六級練習](../client/ready-five/arena.html) 固定陣容，開局已學 QWER，二者共用同一份 WASM。六級開場設定只在該入口載入。
- 觀測中的層數可呈現納瑟斯、維迦的永久累積值，卡薩丁的層數到期後歸零。LSB 原有的層數欄位為 u32。舊英雄 ID 0–9 及十席資料布局不變。

## 戰鬥判斷

[TeamPlan](../rule_based_ai/team.js) 每隊依當次可見資料計算強度。[每席評估](../rule_based_ai/evaluation.js) 再考慮目標接觸位置、雙方等級和血量、裝備、護盾、附近人數、隊友支援時間、本人可用技能和塔的威脅。追擊、短暫換血、遠距消耗、反擊與撤退分開判斷。守家任務也要通過風險檢查。控制器不讀迷霧外即時敵情、敵方冷卻或隱藏指令。

[情境回歸](../reference/evaluation.test.cjs) 保留從玩家回放整理的守家、落後追擊與保護射手案例，另有這次 5v5 找到的問題。兩塔交界處要同時考慮兩座塔。安全的短程護送不因遠方敵人進出視野而來回折返。射手占住路線時，貼身輔助可留在原側。兩個角色重疊時，方向技能使用移動預測或明確的備用方向，地面技維持原點。

支援時間使用直線估算，牆體和臨場走位仍會影響實際到達時間。戰力權重是策略估計，未評估勝率提升。這些回歸案例重建局部條件，原玩家回放中有真人換手，不能用來當成整場自動對戰的結果。

## 驗收紀錄

- 保留 52 個具名案例。登錄前後五位各兩側共十組行為摘要相同。正式包另跑五組個別名單和一組混合名單，各交換兩側。12 場共 877,991 Tick、19,380 筆命令、1,934 個原生與 WASM 檢查點，全部吻合。
- [選角測試](../client/tests/draft.test.cjs) 覆蓋 30 組可選、120 組不可選的席位與英雄配對。瀏覽器逐一驗證五人對戰、練習、換席、控制權交接、75 欄數值頁及 [25 個技能畫面](../client/tests/FIVE_READY.md)。另測 1024×768 至 3840×2160 的主要操作區。
- [V2 對戰](../reference/p34-match.cjs) 使用兩組陣容，各跑一次換邊，涵蓋全部 15 位。四場共 141,251 Tick、70,459 筆命令，皆分出勝負，原生回放與瀏覽器摘要一致。五位新英雄各自用過 QWER。以相同輸入再跑一輪，四場的命令數、終局時間、觀測統計和摘要均一致。這四場只驗收行為和重播。

| 種子 | 換邊 | 勝方 | 終局 Tick | 命令 | 回放摘要前 12 碼 |
| --- | --- | --- | --- | --- | --- |
| 3510402581 | 否 | 紅 | 35089 | 17188 | `279ff6f93e24` |
| 3510402581 | 是 | 藍 | 32061 | 15924 | `ff8dd37fb3bb` |
| 7250 | 否 | 紅 | 35142 | 17238 | `948e5c21b48d` |
| 7250 | 是 | 紅 | 38959 | 20109 | `9849fae0ccf7` |

## 相容性與邊界

PlayerAdapter 保持 A001。LSB 2.2 增列五個 ID，Python 和執行檔須配套。規則包為 LDB17。回放與快照必須符合 R005 和規則指紋。R004 的檔案仍需搭配原規則使用。舊版輸入序列比對依原指紋保留，遇到新指紋會跳過。GUI 匯入不相容的回放時顯示兩個版本並保留選角。

沿用 [P3.3 的數據限制](P3_3_REVIEW.md)，包括布里茨 Q 的鉤子末端尚未逐幀比對。五位使用倉庫現有的模型、特效及普攻音效。原生技能 WEM 音效庫目前涵蓋原十位，本輪未新增音檔。

## 重跑

先按 [README](../README.md) 完成一般建置。以下命令在引擎根目錄執行。瀏覽器測試需要本機 Chrome 和 Playwright。

```powershell
.\run.ps1 release
.\.venv\Scripts\python.exe -B tools/test_v3_support.py
.\.venv\Scripts\python.exe -B tools/p3_preview/registered.py
node reference/p34-match.cjs
.\.venv\Scripts\python.exe -B tools/test_draft_browser.py
.\.venv\Scripts\python.exe -B tools/test_draft_browser.py --normal
.\.venv\Scripts\python.exe -B tools/replay_ui.py
.\.venv\Scripts\python.exe -B client/tests/five_browser.py --check --hd
```
