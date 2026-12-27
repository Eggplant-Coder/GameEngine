# V3 正式與候選技能核對

2026-12-26　[正式表](../content/abilities.json) 10 位、50 欄　·　[候選表](../content/reserve/abilities.json) 12 位、60 欄　·　[數值與流程圖](../引擎數值.html)

逐欄連結到核對時的英文 LoL Wiki 技能模板修訂版。每位英雄的標題連到 Riot Data Dragon 16.24.1 的原始 JSON。採電腦版召喚峽谷資料。卡瑪尚無技能稿，不列入這 110 欄。

## 讀表方式

- 每欄比對技能名稱、施法類型、前搖、基礎消耗與冷卻，並逐招檢閱主要效果、範圍和時間。表內的消耗、冷卻與前搖是目前 V3 值，單值代表各級相同。冷卻不含額外回充與裝備修正。被動欄的冷卻可能代表內部等待時間。
- 88 個 QWER 逐級比對 [Data Dragon](https://developer.riotgames.com/docs/lol#data-dragon) 的 cost 和 cooldown，將共用值展開後各有 87 欄相同。其餘兩欄為不同語義，見下表。Data Dragon 未提供被動技能的統一係數表，tooltip 內也常只有變數名；攻防係數和分段規則主要依據 Wiki。
- DD 距離是 Riot 提供的 range 原值。自我施放、強化普攻、被動、全圖技和蓄力技能都可能填入提示值。實際飛行距離、選取距離、效果半徑、視野半徑及寬度依各項用途核對，沒有一律拿 range 覆蓋。Wiki 的整段寬度與引擎的半寬依 2 倍換算。
- 表中列出每招核對重點與已知限制。這是靜態規則審查加上針對性回歸測試。未實測官方伺服器，也未將候選英雄加入選角。操作順序、碰撞、視野等仍須逐場景驗收。

## 更新與衝突裁決

| 欄位 | 原值或衝突 | 本次處理 |
|---|---|---|
| 阿璃 Q | 回程加速度估值 5100 | 採 Wiki 的 1900。去程 1550 和回程速度上下限 60、2600 不變。 |
| 阿璃 W | 250 ms 就搜尋一般目標，漏掉最近一次普攻 | 250 ms 先查優先群組，400 ms 才允許一般目標。保留最近 3 秒已釋放的普攻對象，核對世代與生命輪次。Wiki 的角速度 75.92°/s 與 2.65 rad/s 不相等，目前保留以施法者為發射點，未擅選軌道角速度。 |
| 雷歐娜 E | 缺少追擊上限 | 劍消失時與最後英雄相距超過 3000 就不定身、不追擊。 |
| 雷歐娜 R | 同一模板的 inner radius 為 100，Epicenter 為 175，指示器標示 120 | 採明確標為 Epicenter 的 175。暈眩圈與 325 傷害圈皆按中心距離判定，不再疊加目標半徑。屬於來源衝突下的選擇。 |
| 伊澤瑞爾 R | 距離 22000，飛行視野 300 | Wiki 註明全圖，採 DD 的 25000 作上限。視野半徑依 Wiki 改為 650，碰撞半徑維持 160。 |
| 菲艾 R | 未限制目標突然移遠後的追擊 | 採 Wiki 明列的估值 1500，以追擊當下雙方距離判斷。精確加速曲線未提供。 |
| 拉克絲 Q | 1240 被標記為中心射程 | 依 Wiki 的 CR、ER 標記改為中心 1300 與邊緣 1240，主飛行距離仍為 1300。未將兩者相加。 |
| 魔甘娜 E、索拉卡 W | 缺少選取容錯 | 依 [Targeting Forgiveness](https://wiki.leagueoflegends.com/en-us/Targeting#Targeting_Forgiveness) 補 175。正式版滑鼠直接未命中才找附近友方英雄。候選稿只存設定，不放寬施法距離。 |
| 趙信 W | 先前只有 4 次與 150 ms 視窗 | Wiki 提示列出 0、50、100、150 ms。首跳和間隔各自記錄，按絕對期限對齊至相對 Tick 0、2、4、5。突刺獨立在 Tick 16。 |
| 維迦 W | DD 的冷卻為 0，Wiki 有層數公式 | 保留 8 秒基礎冷卻，每 50 層乘 0.9。從起手計時 1200 ms，對齊後 1221 ms。延遲中有視野，但視野半徑未明。 |
| 阿姆姆 W | DD 的 cost 為 8，V3 施放成本為 0 | 8 是每秒耗魔，已由 Toggle 負責。保留開啟成本 0，避免額外扣費。 |
| 伊澤瑞爾 Q、W | Wiki 的輸入標為 Location，DD 距離 1150 | 選點決定方向，兩者依 Wiki 沿直線飛行 1200，不在點擊位置建立區域。保留引擎 Direction 表示法。 |
| 崔絲塔娜 E | 模板內部保留 0.75 變數，正文列暴擊率最多增傷 40% | 使用正文的 0.4，不把未使用的變數當作現行傷害倍率。 |
| 賈克斯 Q、E | Q 的受影響者列為敵人，E 對野怪為 9000 | [守衛條目](https://wiki.leagueoflegends.com/en-us/Ward)確認 Q 能選友方守衛，傷害另限敵方。E 的 9000 是 Wiki 明列的占位值，僅限最大生命比例部分。 |

## 尚未解決的來源缺口

優先核對維迦 R 彈速、墨菲特 W 錐形距離及角度、賈克斯 Q 跳躍速度與落地命中距離、古拉格斯 E 擊退距離。其他近似值、未定首跳、視野半徑與重疊門檻見[草案備註](../content/reserve/manifest.json)。Wiki 沒提供獨立視野半徑時，不拿傷害半徑代填。正式技能也有估值，例如易大師二擊延遲、雷歐娜 E 位移速度、菲艾 E 錐角、達瑞斯 E 拉取時間。

## 驗證紀錄

- 110 欄技能逐列核對打包資料的名稱、欄位、前搖、消耗與冷卻，並檢查報告引用的 110 個修訂編號和 DD 距離。正式、候選技能圖分別為 50 和 60 張。
- 465 項核心測試、20 項整合測試及 3 項技能圖打包測試通過。依單局範圍略過兩項跨 World 測試。
- [技能回歸案例](../sim-core/src/spells_test/skill_review.rs)檢查回程加速度、搜尋時點、最近普攻記憶、兩種追擊上限、中心圈邊界和飛行視野。[草案測試](../sim-core/src/spells_test/v3_reserve.rs)涵蓋斬擊排程、末跳與重複消耗。
- [原生與瀏覽器比對](../reference/v3.mjs)在 454 Tick、38 筆請求下結果一致。Chrome 對局測試沒有錯誤或遺失事件。這些測試不代表 110 欄都已通過實戰驗收。

## 版本

包含額外搜尋時點的正式資料包為 LDB13。新增普攻對象記憶後，快照為 LSS8。啟動舊版錄製的回放須使用原本的規則版本。席位、控制協定、33 ms Tick 和可玩名錄不變。

## 正式技能　10 位，50 欄

### Ashe · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Ashe.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Frost Shot](https://wiki.leagueoflegends.com/en-us/Template:Data_Ashe/Frost_Shot?oldid=4062251) | — | — | 0 | — | 普攻及技能緩速 2 秒，20% 至 30%，暴擊先加倍再衰減。 |
| [Q Ranger's Focus](https://wiki.leagueoflegends.com/en-us/Template:Data_Ashe/Ranger%27s_Focus?oldid=4053426) | 0 | 30 | 0 | 400 | 4 層，強化 6 秒。五箭合計 110% 至 130% AD，與單箭倍率分開。 |
| [W Volley](https://wiki.leagueoflegends.com/en-us/Template:Data_Ashe/Volley?oldid=4007430) | 0.25 | 75/70/65/60/55 | 18/14.5/11/7.5/4 | 1200 | 射程 1200，起點前移 75，7 至 11 箭，單箭全寬 20。同一目標限傷一次。Wiki 的個別箭距有例外。 |
| [E Hawkshot](https://wiki.leagueoflegends.com/en-us/Template:Data_Ashe/Hawkshot?oldid=4092002) | 0.25 | 0 | 5 | 25000 | 每次用一層充能，法力消耗 0。視野半徑 1000，終點保留 5 秒。 |
| [R Enchanted Crystal Arrow](https://wiki.leagueoflegends.com/en-us/Template:Data_Ashe/Enchanted_Crystal_Arrow?oldid=4100985) | 0.25 | 100 | 100/80/60 | 25000 | 全圖，初速 1500、上限 2100、加速度 200。碰撞全寬 260，爆炸半徑 400，飛行視野 350。 |

### Garen · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Garen.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Perseverance](https://wiki.leagueoflegends.com/en-us/Template:Data_Garen/Perseverance?oldid=4038338) | — | — | 8 | — | 受特定傷害中斷回復 8 秒，非一般技能冷卻。每 5 秒回復比例 1.5% 至 10.1%。 |
| [Q Decisive Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Garen/Decisive_Strike?oldid=4085605) | 0 | 0 | 8 | 300 | 強化保留 4.5 秒，移速增益 35%，沉默 1.5 秒。DD 300 不作指定施法距離。 |
| [W Courage](https://wiki.leagueoflegends.com/en-us/Template:Data_Garen/Courage?oldid=4064595) | 0 | 0 | 22/19.5/17/14.5/12 | 0 | 150 層，每層雙防 0.2。護盾與韌性 750 ms，減傷 4 秒。 |
| [E Judgment](https://wiki.leagueoflegends.com/en-us/Template:Data_Garen/Judgment?oldid=4097376) | 0 | 0 | 9/8.25/7.5/6.75/6 | 325 | 半徑 325，3 秒從 7 轉起算，6 次降甲 25%，最近敵人倍率 1.25。 |
| [R Demacian Justice](https://wiki.leagueoflegends.com/en-us/Template:Data_Garen/Demacian_Justice?oldid=4042864) | 0.435 | 0 | 120/100/80 | 400 | 距離 400，基礎真傷 125/200/275，另計 25/30/35% 已損生命。 |

### MasterYi · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/MasterYi.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Double Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Master_Yi/Double_Strike?oldid=4057839) | — | — | 0 | — | 3 層後觸發，二擊 50% AD。300 是替代目標範圍，額外延遲為估值。 |
| [Q Alpha Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Master_Yi/Alpha_Strike?oldid=4100320) | 0 | 50/55/60/65/70 | 20/19.5/19/18.5/18 | 600 | 距離與跳轉半徑 600，4 次標記，每次 231 ms，重擊同目標倍率 25%。 |
| [W Meditate](https://wiki.leagueoflegends.com/en-us/Template:Data_Master_Yi/Meditate?oldid=4039653) | 0 | 40 | 10 | 20 | 引導最多 4 秒，每 500 ms 治療。起始減傷 70%，首跳相位非固定。 |
| [E Wuju Style](https://wiki.leagueoflegends.com/en-us/Template:Data_Master_Yi/Wuju_Style?oldid=3959670) | 0 | 0 | 14 | 20 | 5 秒附加真傷 20 至 40 加 35% 額外 AD。 |
| [R Highlander](https://wiki.leagueoflegends.com/en-us/Template:Data_Master_Yi/Highlander?oldid=4060364) | 0 | 100 | 85 | 1 | 持續 7 秒，參與擊殺延長 7 秒並減少基礎技能剩餘冷卻 70%。 |

### Ahri · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Ahri.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Essence Theft](https://wiki.leagueoflegends.com/en-us/Template:Data_Ahri/Essence_Theft?oldid=4038191) | — | — | 0 | — | 9 枚碎片回復，擊殺參與判定 3 秒，兩種治療各自隨等級成長。 |
| [Q Orb of Deception](https://wiki.leagueoflegends.com/en-us/Template:Data_Ahri/Orb_of_Deception?oldid=4074380) | 0.25 | 55/65/75/85/95 | 7 | 970 | 去程 900，末端圓半徑 100。回程速度 60 至 2600，加速度改 1900。DD 970 與飛行距離不同。 |
| [W Fox-Fire](https://wiki.leagueoflegends.com/en-us/Template:Data_Ahri/Fox-Fire?oldid=4074423) | 0 | 30 | 9/8/7/6/5 | 700 | 250 ms 優先，400 ms 一般搜尋，最近普攻記憶 3 秒。搜尋半徑 725/550，DD 700。尚未模擬三顆火焰各自的軌道。 |
| [E Charm](https://wiki.leagueoflegends.com/en-us/Template:Data_Ahri/Charm?oldid=4074445) | 0.25 | 60 | 12 | 975 | 距離 1000、全寬 120、彈速 1550。DD 975。 |
| [R Spirit Rush](https://wiki.leagueoflegends.com/en-us/Template:Data_Ahri/Spirit_Rush?oldid=4074438) | 0 | 100 | 140/120/100 | 450 | 位移最遠 500，落地搜尋 600。初始兩次重施、最多儲存三次。DD 450。 |

### Leona · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Leona.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Sunlight](https://wiki.leagueoflegends.com/en-us/Template:Data_Leona/Sunlight?oldid=4038401) | — | — | 0 | — | 標記 2.5 秒，隊友觸發 32 至 151 魔傷。 |
| [Q Shield of Daybreak](https://wiki.leagueoflegends.com/en-us/Template:Data_Leona/Shield_of_Daybreak?oldid=4085325) | 0 | 30/35/40/45/50 | 5 | 100 | 強化保留 6 秒，增加 50 射程，暈眩 1 秒。 |
| [W Eclipse](https://wiki.leagueoflegends.com/en-us/Template:Data_Leona/Eclipse?oldid=4042253) | 0 | 60 | 14/13/12/11/10 | 450 | 半徑 450，防禦 3 秒，命中延長 3 秒，固定減傷最多抵一半。 |
| [E Zenith Blade](https://wiki.leagueoflegends.com/en-us/Template:Data_Leona/Zenith_Blade?oldid=4007645) | 0.25 | 40/45/50/55/60 | 12/10.5/9/7.5/6 | 875 | 射程 900，飛行速度 2000。劍消失時最後英雄超過 3000 則不追擊。DD 875。位移速度仍為估值。 |
| [R Solar Flare](https://wiki.leagueoflegends.com/en-us/Template:Data_Leona/Solar_Flare?oldid=4007649) | 0.25 | 100 | 90/75/60 | 1200 | 距離 1200，傷害半徑 325，中心 175，視野 800。Wiki 同頁另有 100，見裁決。 |

### Ezreal · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Ezreal.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Rising Spell Force](https://wiki.leagueoflegends.com/en-us/Template:Data_Ezreal/Rising_Spell_Force?oldid=3932280) | — | — | 0 | — | 每層 10% 攻速，最多 5 層，持續 6 秒。 |
| [Q Mystic Shot](https://wiki.leagueoflegends.com/en-us/Template:Data_Ezreal/Mystic_Shot?oldid=4064006) | 0.25 | 28/31/34/37/40 | 5.5/5.25/5/4.75/4.5 | 1150 | 射程 1200，全寬 120。命中退還 1.5 秒冷卻。DD 1150。 |
| [W Essence Flux](https://wiki.leagueoflegends.com/en-us/Template:Data_Ezreal/Essence_Flux?oldid=4095254) | 0.25 | 50 | 8 | 1150 | 射程 1200，全寬 160，印記 4 秒。DD 1150。 |
| [E Arcane Shift](https://wiki.leagueoflegends.com/en-us/Template:Data_Ezreal/Arcane_Shift?oldid=3989862) | 0.25 | 70 | 26/23/20/17/14 | 475 | 位移 475，追蹤彈搜尋 750，彈速 2000。命中顯形 1 秒。 |
| [R Trueshot Barrage](https://wiki.leagueoflegends.com/en-us/Template:Data_Ezreal/Trueshot_Barrage?oldid=4102262) | 1 | 100 | 120/105/90 | 25000 | 全圖用 DD 25000 表示，視野半徑 650，彈體全寬 320。一般與次級目標分開計傷。 |

### Darius · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Darius.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Hemorrhage](https://wiki.leagueoflegends.com/en-us/Template:Data_Darius/Hemorrhage?oldid=4100526) | — | — | 0 | — | 5 秒共四跳，每 1250 ms 一次。每層 13 至 30 加 25% 額外 AD。野怪倍率 2.5。 |
| [Q Decimate](https://wiki.leagueoflegends.com/en-us/Template:Data_Darius/Decimate?oldid=4088338) | 0 | 25/30/35/40/45 | 9/7.75/6.5/5.25/4 | 1 | 外半徑 460、內半徑 240，延遲 750 ms。外圈每名符合條件的目標回復 17% 已損生命，最多 3 名。 |
| [W Crippling Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Darius/Crippling_Strike?oldid=4013692) | 0 | 40 | 5 | 300 | 額外射程 25，緩速 90% 持續 1 秒。擊殺回魔並退半冷卻。 |
| [E Apprehend](https://wiki.leagueoflegends.com/en-us/Template:Data_Darius/Apprehend?oldid=3906616) | 0.25 | 70/60/50/40/30 | 26/23.5/21/18.5/16 | 535 | 錐形 535、50°，穿甲 20% 至 40%。反彈距離為估值，視野半徑缺獨立來源。 |
| [R Noxian Guillotine](https://wiki.leagueoflegends.com/en-us/Template:Data_Darius/Noxian_Guillotine?oldid=4004898) | 0.3667 | 100/100/0 | 120/100/80 | 460 | 距離 475，每層增傷 20%，150 ms 擊殺判定，重施窗 20 秒。DD 460。 |

### Vi · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Vi.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Blast Shield](https://wiki.leagueoflegends.com/en-us/Template:Data_Vi/Blast_Shield?oldid=4064865) | — | — | 16–12 | — | 護盾為最大生命 10%，3 秒。被動冷卻 16 至 12 秒，觸發 W 減少 4 秒。 |
| [Q Vault Breaker](https://wiki.leagueoflegends.com/en-us/Template:Data_Vi/Vault_Breaker?oldid=3921391) | 0 | 50/60/70/80/90 | 12/10.5/9/7.5/6 | 250 | 蓄力 1.25 秒，距離 250 至 725、速度 1450 至 1540。DD 250 是下限。 |
| [W Denting Blows](https://wiki.leagueoflegends.com/en-us/Template:Data_Vi/Denting_Blows?oldid=3932548) | 0 | 0 | 0 | 750 | 第三擊傷害 4% 至 8% 最大生命，降甲 20%，持續 4 秒。DD 750 非被動施法距離。 |
| [E Relentless Force](https://wiki.leagueoflegends.com/en-us/Template:Data_Vi/Relentless_Force?oldid=4095268) | 0 | 26/32/38/44/50 | 1 | 400 | 兩層，回充 12 至 8 秒。錐形半徑 600，角度為估值。DD 400。 |
| [R Cease and Desist](https://wiki.leagueoflegends.com/en-us/Template:Data_Vi/Cease_and_Desist?oldid=4004943) | 0.25 | 100 | 140/115/90 | 800 | 鎖定 800，初速 800。追蹤上限採 Wiki 估值 1500，抓取約 1.05 秒，擊飛 1.3 秒。加速函式未提供。 |

### Lux · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Lux.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Illumination](https://wiki.leagueoflegends.com/en-us/Template:Data_Lux/Illumination?oldid=4059694) | — | — | 0 | — | 標記 6 秒，傷害 30 至 200 加 35% AP。R 短印記延長範圍 5000 為估值。 |
| [Q Light Binding](https://wiki.leagueoflegends.com/en-us/Template:Data_Lux/Light_Binding?oldid=4007675) | 0.25 | 50 | 10 | 1175 | 中心射程 1300、邊緣資料 1240，原先誤標為中心。最多兩名。DD 1175。 |
| [W Prismatic Barrier](https://wiki.leagueoflegends.com/en-us/Template:Data_Lux/Prismatic_Barrier?oldid=3992656) | 0.25 | 60/65/70/75/80 | 12/11.5/11/10.5/10 | 1150 | 距離 1175、全寬 220、初速 2400，兩次護盾。DD 1150。Wiki 未提供完整加減速函式。 |
| [E Lucent Singularity](https://wiki.leagueoflegends.com/en-us/Template:Data_Lux/Lucent_Singularity?oldid=4007677) | 0.25 | 70/80/90/100/110 | 10/9.5/9/8.5/8 | 1100 | 射程 1100，半徑 310，視野 650，最多持續 5 秒。 |
| [R Final Spark](https://wiki.leagueoflegends.com/en-us/Template:Data_Lux/Final_Spark?oldid=3919833) | 1 | 100 | 60/50/40 | 3340 | 距離 3400，全寬 200，命中揭露 1.5 秒。DD 3340。周圍視野缺數值。 |

### Morgana · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Morgana.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Soul Siphon](https://wiki.leagueoflegends.com/en-us/Template:Data_Morgana/Soul_Siphon?oldid=3985603) | — | — | 0 | — | 依符合條件的技能實傷回復 18%。 |
| [Q Dark Binding](https://wiki.leagueoflegends.com/en-us/Template:Data_Morgana/Dark_Binding?oldid=3936353) | 0.25 | 50/55/60/65/70 | 10 | 1250 | 距離 1300、全寬 140、彈速 1200，定身 2 至 3 秒。DD 1250。 |
| [W Tormented Shadow](https://wiki.leagueoflegends.com/en-us/Template:Data_Morgana/Tormented_Shadow?oldid=4065640) | 0.25 | 70/80/90/100/110 | 12 | 900 | 射程 900，半徑 280，5 秒共 10 跳。缺血最多兩倍，野怪倍率 1.7。 |
| [E Black Shield](https://wiki.leagueoflegends.com/en-us/Template:Data_Morgana/Black_Shield?oldid=4050925) | 0 | 80 | 26/23.5/21/18.5/16 | 800 | 射程 800，護盾 5 秒，另記錄 175 選取容錯半徑。 |
| [R Soul Shackles](https://wiki.leagueoflegends.com/en-us/Template:Data_Morgana/Soul_Shackles?oldid=4020315) | 0.35 | 100 | 120/110/100 | 625 | 施放門檻 575，初始鎖鏈與斷鏈基準 625，持續 3 秒。 |

## 候選草案　12 位，60 欄

### Veigar · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Veigar.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Phenomenal Evil Power](https://wiki.leagueoflegends.com/en-us/Template:Data_Veigar/Phenomenal_Evil_Power?oldid=3932550) | — | — | 0 | — | 技能命中英雄 +1，參與擊殺 +5，每層 1 AP。 |
| [Q Baleful Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Veigar/Baleful_Strike?oldid=4050924) | 0.25 | 30/35/40/45/50 | 6/5.5/5/4.5/4 | 1000 | 中心距離 1050，邊緣 990，最多 2 名。DD 1000。 |
| [W Dark Matter](https://wiki.leagueoflegends.com/en-us/Template:Data_Veigar/Dark_Matter?oldid=4086048) | 0.25 | 60/65/70/75/80 | 8 | 950 | 起手後 1200 ms，按 Tick 對齊為 1221 ms。DD 冷卻列 0，保留基礎 8 秒，每 50 層乘 0.9。預警視野半徑未提供。 |
| [E Event Horizon](https://wiki.leagueoflegends.com/en-us/Template:Data_Veigar/Event_Horizon?oldid=4099032) | 0.25 | 70/75/80/85/90 | 20/18.5/17/15.5/14 | 725 | 範圍 725，環外 411、內 290，持續 3 秒，重複控制鎖定 4.5 秒。 |
| [R Primordial Burst](https://wiki.leagueoflegends.com/en-us/Template:Data_Veigar/Primordial_Burst?oldid=4004085) | 0.25 | 100 | 120/90/60 | 650 | 距離 650，基礎 175/250/325，缺血倍率上限 2。追蹤彈速未提供。 |

### Malphite · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Malphite.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Granite Shield](https://wiki.leagueoflegends.com/en-us/Template:Data_Malphite/Granite_Shield?oldid=3973718) | — | — | 8/7/6 | — | 護盾為最大生命 10%，冷卻 8/7/6 秒，等級門檻 1/7/13。 |
| [Q Seismic Shard](https://wiki.leagueoflegends.com/en-us/Template:Data_Malphite/Seismic_Shard?oldid=4003493) | 0.25 | 70/75/80/85/90 | 8 | 625 | 距離 625，彈速 1200，緩速與移速偷取 3 秒。 |
| [W Thunderclap](https://wiki.leagueoflegends.com/en-us/Template:Data_Malphite/Thunderclap?oldid=4091409) | 0 | 30/35/40/45/50 | 10/9.5/9/8.5/8 | 400 | 首擊額外射程 50，增強 6 秒，錐形持續 5 秒。DD 400 未標示為錐形尺寸，距離與角度仍未知。 |
| [E Ground Slam](https://wiki.leagueoflegends.com/en-us/Template:Data_Malphite/Ground_Slam?oldid=3985874) | 0.2419 | 50/55/60/65/70 | 7 | 400 | 半徑 400，60 至 200 加 60% AP 和 40% 物防，降低攻速 3 秒。 |
| [R Unstoppable Force](https://wiki.leagueoflegends.com/en-us/Template:Data_Malphite/Unstoppable_Force?oldid=4074437) | 0 | 100 | 130/115/100 | 1000 | 距離 1000，半徑 325，速度 1500 加移速，擊飛 1.5 秒。 |

### Amumu · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Amumu.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Cursed Touch](https://wiki.leagueoflegends.com/en-us/Template:Data_Amumu/Cursed_Touch?oldid=4046475) | — | — | 0 | — | 詛咒 3 秒，取減免前魔法傷害的 10% 追加真傷。 |
| [Q Bandage Toss](https://wiki.leagueoflegends.com/en-us/Template:Data_Amumu/Bandage_Toss?oldid=4007564) | 0.25 | 50 | 3 | 1100 | 距離 1100，彈速 2000，移速 1800，回充 16 至 12 秒。追蹤 2000 為估值。 |
| [W Despair](https://wiki.leagueoflegends.com/en-us/Template:Data_Amumu/Despair?oldid=4006735) | 0 | 0 | 1 | 300 | DD cost 為每秒 8，啟動不另扣 8。Wiki 半徑 350，DD 300。每 500 ms 一跳，首跳相位未提供。 |
| [E Tantrum](https://wiki.leagueoflegends.com/en-us/Template:Data_Amumu/Tantrum?oldid=3996197) | 0.25 | 35 | 9/8/7/6/5 | 350 | 半徑 350。物理減傷 5 至 13，最多抵一半。受普攻退還 750 ms 冷卻。 |
| [R Curse of the Sad Mummy](https://wiki.leagueoflegends.com/en-us/Template:Data_Amumu/Curse_of_the_Sad_Mummy?oldid=3953818) | 0.25 | 100/150/200 | 150/125/100 | 550 | 半徑 550，傷害 200/300/400 加 80% AP，暈眩 1.5 秒。 |

### Soraka · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Soraka.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Salvation](https://wiki.leagueoflegends.com/en-us/Template:Data_Soraka/Salvation?oldid=3681502) | — | — | 0 | — | 低生命隊友偵測 2500，朝目標移動加速 90%。 |
| [Q Starcall](https://wiki.leagueoflegends.com/en-us/Template:Data_Soraka/Starcall?oldid=3953362) | 0.25 | 45/50/55/60/65 | 8/7/6/5/4 | 810 | 射程 800、半徑 265，依距離 250 至 1000 ms。DD 810。回程速度、視野半徑未提供，12 跳權重屬近似。 |
| [W Astral Infusion](https://wiki.leagueoflegends.com/en-us/Template:Data_Soraka/Astral_Infusion?oldid=4007066) | 0.25 | 40/45/50/55/60 | 6/5/4/3/2 | 550 | 距離 550，補上選取容錯 175。另付 10% 最大生命，回春期間減免 80% 至 100%。 |
| [E Equinox](https://wiki.leagueoflegends.com/en-us/Template:Data_Soraka/Equinox?oldid=3907153) | 0.25 | 70/75/80/85/90 | 20/19/18/17/16 | 925 | 距離 925，半徑 260，1.5 秒後再傷害及定身。Wiki 未另列沉默與傷害的半徑差。 |
| [R Wish](https://wiki.leagueoflegends.com/en-us/Template:Data_Soraka/Wish?oldid=3907154) | 0.25 | 100 | 150/135/120 | 25000 | 全圖。低於 40% 生命增強至 1.5 倍。 |

### Kassadin · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Kassadin.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Void Stone](https://wiki.leagueoflegends.com/en-us/Template:Data_Kassadin/Void_Stone?oldid=4103285) | — | — | 0 | — | 常駐幽靈化與 10% 魔法減傷。 |
| [Q Null Sphere](https://wiki.leagueoflegends.com/en-us/Template:Data_Kassadin/Null_Sphere?oldid=4098919) | 0.25 | 60/65/70/75/80 | 9/8.5/8/7.5/7 | 650 | 射程 650、彈速 1400，魔法護盾 1.5 秒。命中中斷引導。 |
| [W Nether Blade](https://wiki.leagueoflegends.com/en-us/Template:Data_Kassadin/Nether_Blade?oldid=4022982) | 0 | 1 | 7 | 1 | 額外射程 50，強化 5 秒，回復已損魔力 4% 至 6%，英雄乘 5。 |
| [E Force Pulse](https://wiki.leagueoflegends.com/en-us/Template:Data_Kassadin/Force_Pulse?oldid=4007623) | 0.25 | 60/65/70/75/80 | 21/20/19/18/17 | 400 | 錐形 600、78°。施法偵測 1800，退還 750 ms。DD 400。 |
| [R Riftwalk](https://wiki.leagueoflegends.com/en-us/Template:Data_Kassadin/Riftwalk?oldid=4060363) | 0.25 | 40 | 5/3.5/2 | 500 | 閃現距離 500、傷害半徑 270，耗魔由 40 逐層倍增至 640，先計傷再加層。 |

### Nasus · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Nasus.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Soul Eater](https://wiki.leagueoflegends.com/en-us/Template:Data_Nasus/Soul_Eater?oldid=4057470) | — | — | 0 | — | 等級 1/7/13 取得 10/15/20% 生命偷取。 |
| [Q Siphoning Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Nasus/Siphoning_Strike?oldid=4091418) | 0 | 20 | 7.5/6.5/5.5/4.5/3.5 | 255 | 額外射程 50，強化 10 秒，擊殺加 4 或 10。167 ms 前搖為估值。 |
| [W Wither](https://wiki.leagueoflegends.com/en-us/Template:Data_Nasus/Wither?oldid=4064193) | 0.25 | 80 | 15/14/13/12/11 | 700 | 距離 700，5 秒，緩速初始 35%，降攻速取緩速的 75%。 |
| [E Spirit Fire](https://wiki.leagueoflegends.com/en-us/Template:Data_Nasus/Spirit_Fire?oldid=4035787) | 0.25 | 60/70/80/90/100 | 12 | 650 | 射程 650，傷害半徑 400，視野半徑 200，視野約 2.5 秒。延遲起算點未註明。 |
| [R Fury of the Sands](https://wiki.leagueoflegends.com/en-us/Template:Data_Nasus/Fury_of_the_Sands?oldid=4007699) | 0.2 | 100 | 120/100/80 | 400 | 15 秒，每 500 ms 一跳，每秒最多 240。光環基礎半徑 400，首跳時機未提供。 |

### Blitzcrank · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Blitzcrank.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Mana Barrier](https://wiki.leagueoflegends.com/en-us/Template:Data_Blitzcrank/Mana_Barrier?oldid=3908089) | — | — | 90 | — | 低血觸發，最大魔力 35% 護盾，持續 10 秒，冷卻 90 秒。 |
| [Q Rocket Grab](https://wiki.leagueoflegends.com/en-us/Template:Data_Blitzcrank/Rocket_Grab?oldid=4026708) | 0.25 | 100 | 20/19/18/17/16 | 1079 | Wiki 1115 包含末端檢查，彈體 1080，DD 1079。命中後鎖定約 250 ms。 |
| [W Overdrive](https://wiki.leagueoflegends.com/en-us/Template:Data_Blitzcrank/Overdrive?oldid=3906572) | 0 | 75 | 15 | 1 | 5 秒，初始加速 60% 至 80%，衰減至 10%，結束後緩速 1.5 秒。 |
| [E Power Fist](https://wiki.leagueoflegends.com/en-us/Template:Data_Blitzcrank/Power_Fist?oldid=4041159) | 0 | 25 | 7/6.5/6/5.5/5 | 300 | 5 秒強化，額外 100% AD 加 25% AP，擊飛 1 秒。 |
| [R Static Field](https://wiki.leagueoflegends.com/en-us/Template:Data_Blitzcrank/Static_Field?oldid=3956748) | 0.25 | 100 | 60/40/20 | 600 | 半徑 600，先破盾、後傷害，沉默 500 ms。被動落雷間隔 1 秒。 |

### Gragas · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Gragas.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Happy Hour](https://wiki.leagueoflegends.com/en-us/Template:Data_Gragas/Happy_Hour?oldid=3985369) | — | — | 12/10/8/6 | — | 施法回復 5.5% 最大生命，冷卻 12/10/8/6 秒。 |
| [Q Barrel Roll](https://wiki.leagueoflegends.com/en-us/Template:Data_Gragas/Barrel_Roll?oldid=3907002) | 0.25 | 80 | 10/9/8/7/6 | 850 | 射程 850，彈速 1000，半徑 250。落地後才能重施，2 秒發酵至 1.5 倍，4 秒到期。視野半徑未提供。 |
| [W Drunken Rage](https://wiki.leagueoflegends.com/en-us/Template:Data_Gragas/Drunken_Rage?oldid=4013236) | 0 | 30 | 5 | 20 | 750 ms 引導，減傷 2.5 秒，強化攻擊半徑 250，最大生命部分對野怪上限 300。 |
| [E Body Slam](https://wiki.leagueoflegends.com/en-us/Template:Data_Gragas/Body_Slam?oldid=4007602) | 0 | 50 | 14/13.5/13/12.5/12 | 600 | 衝刺 600，速度 910，碰撞半徑 180，命中退冷卻 40%。擊退距離未提供。 |
| [R Explosive Cask](https://wiki.leagueoflegends.com/en-us/Template:Data_Gragas/Explosive_Cask?oldid=3906845) | 0.25 | 100 | 100/85/70 | 1000 | 距離 1000，飛行 500 ms，爆炸半徑 400，擊退 900，視野 1 秒。視野半徑未提供。 |

### Tristana · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Tristana.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Draw a Bead](https://wiki.leagueoflegends.com/en-us/Template:Data_Tristana/Draw_a_Bead?oldid=4101046) | — | — | 0 | — | 1 至 18 級增加 0 至 150 射程，也影響 E 和 R。 |
| [Q Rapid Fire](https://wiki.leagueoflegends.com/en-us/Template:Data_Tristana/Rapid_Fire?oldid=4088365) | 0 | 15/20/25/30/35 | 20/19/18/17/16 | 20 | 攻速 40% 至 120%，持續 7 秒。 |
| [W Rocket Jump](https://wiki.leagueoflegends.com/en-us/Template:Data_Tristana/Rocket_Jump?oldid=4007758) | 0.25 | 30/35/40/45/50 | 22/20/18/16/14 | 900 | 最遠 900，落地半徑 350，減速 40% 持續 2 秒。速度 1100 為參考值，距離地形修正未知。 |
| [E Explosive Charge](https://wiki.leagueoflegends.com/en-us/Template:Data_Tristana/Explosive_Charge?oldid=4008204) | 0.225625 | 50/55/60/65/70 | 16/15.5/15/14.5/14 | 550 | 基礎射程 550，前搖隨攻速，基準 225.625 ms。4 秒或四層引爆，每層增加 25%，暴擊採正文 40%。 |
| [R Buster Shot](https://wiki.leagueoflegends.com/en-us/Template:Data_Tristana/Buster_Shot?oldid=4095799) | 0.25 | 100 | 100 | 550 | 基礎射程 550，彈速 2000，擊退 600/800/1000，暈眩 400/550/700 ms。 |

### Chogath · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Chogath.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Carnivore](https://wiki.leagueoflegends.com/en-us/Template:Data_Cho%27Gath/Carnivore?oldid=4038297) | — | — | 0 | — | 擊殺回復 18 至 52 生命及 4.72 至 9.48 魔力。 |
| [Q Rupture](https://wiki.leagueoflegends.com/en-us/Template:Data_Cho%27Gath/Rupture?oldid=4094421) | 0.5 | 50 | 6 | 950 | 射程 950，前搖 500 ms。釋放後再延遲 627 ms，擊飛 1 秒後緩速 1.5 秒。 |
| [W Feral Scream](https://wiki.leagueoflegends.com/en-us/Template:Data_Cho%27Gath/Feral_Scream?oldid=4052916) | 0.5 | 70/75/80/85/90 | 11/10.5/10/9.5/9 | 300 | 錐形距離 650、60°，沉默 1.6 至 2 秒。DD 300。 |
| [E Vorpal Spikes](https://wiki.leagueoflegends.com/en-us/Template:Data_Cho%27Gath/Vorpal_Spikes?oldid=4057853) | 0 | 30 | 8/7/6/5/4 | 40 | 3 次強化，彈速 1475。七段寬度 340 至 500，最後兩個門檻的容差重疊，未替 Wiki 猜裁決順序。 |
| [R Feast](https://wiki.leagueoflegends.com/en-us/Template:Data_Cho%27Gath/Feast?oldid=3932267) | 0.25 | 100 | 80/70/60 | 175 | 基礎射程 175，每層加 2.5，上限 25。小兵與非史詩野怪共用六層限制。 |

### XinZhao · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/XinZhao.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Determination](https://wiki.leagueoflegends.com/en-us/Template:Data_Xin_Zhao/Determination?oldid=4051470) | — | — | 0 | — | 三層消耗。傷害在 OnAttack、治療在 OnHit 分開消耗，各自依等級門檻縮放。 |
| [Q Three Talon Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Xin_Zhao/Three_Talon_Strike?oldid=4088383) | 0 | 30 | 7/6.5/6/5.5/5 | 375 | 三次強化，5 秒內刷新，第三下擊飛 750 ms，其他技能退還 1 秒。 |
| [W Wind Becomes Lightning](https://wiki.leagueoflegends.com/en-us/Template:Data_Xin_Zhao/Wind_Becomes_Lightning?oldid=4026481) | 0.5 | 60 | 12/11/10/9/8 | 1000 | 斬擊從起手 0/50/100/150 ms，突刺在 500 ms 釋放。突刺 1000、寬 80。自我暴露半徑未確認。 |
| [E Audacious Charge](https://wiki.leagueoflegends.com/en-us/Template:Data_Xin_Zhao/Audacious_Charge?oldid=4088384) | 0 | 60 | 11 | 650 | 一般距離 650，挑戰目標 1100，速度 2500，範圍 250。選取容錯 200。 |
| [R Crescent Guard](https://wiki.leagueoflegends.com/en-us/Template:Data_Xin_Zhao/Crescent_Guard?oldid=4008632) | 0.35 | 100 | 120/110/100 | 500 | 半徑 500，750 ms 最多擊退 700。防護半徑 450，傷害結算時判斷來源。未假設等速。 |

### Jax · [Riot 資料](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Jax.json)

| Wiki 技能與修訂 | 前搖秒 | 消耗 | 冷卻秒 | DD 距離 | 核對與採用依據 |
|---|---:|---:|---:|---:|---|
| [P Relentless Assault](https://wiki.leagueoflegends.com/en-us/Template:Data_Jax/Relentless_Assault?oldid=4101211) | — | — | 0 | — | 8 層，2.5 秒後每 250 ms 減一層。河道閒置 10 秒，平均 15 秒釣一尾，分布未提供。 |
| [Q Leap Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Jax/Leap_Strike?oldid=4026413) | 0 | 50 | 8/7.5/7/6.5/6 | 700 | 距離 700，排除建築，可跳友方守衛。傷害僅限落地時仍在範圍內的敵人，速度與命中距離未提供。 |
| [W Empower](https://wiki.leagueoflegends.com/en-us/Template:Data_Jax/Empower?oldid=3973571) | 0 | 30 | 7/6/5/4/3 | 300 | 保留 10 秒，強化下一次普攻或 Q。對建築一半，額外普攻距離 50。 |
| [E Counter Strike](https://wiki.leagueoflegends.com/en-us/Template:Data_Jax/Counter_Strike?oldid=4026415) | 0 | 50/60/70/80/90 | 17/15/13/11/9 | 300 | 半徑 375，1 秒後可重施，2 秒自動結束。DD 300。野怪最大生命比例部分上限 9000 為 Wiki 占位值。 |
| [R Grandmaster-at-Arms](https://wiki.leagueoflegends.com/en-us/Template:Data_Jax/Grandmaster-at-Arms?oldid=3973573) | 0.25 | 100 | 110/100/90 | 260 | 半徑 375，DD 260。前搖 250 ms 可移動，雙防 8 秒。每多一名命中英雄增加抗性，魔防增量為物防的 60%。 |
