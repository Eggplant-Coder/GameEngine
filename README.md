# 峽谷對戰

Windows 本機 5v5 模擬器。Rust 負責對局規則，瀏覽器以 Three.js 和 WebGL 2 顯示戰場。可以用鍵鼠玩一局，也可以用 Python 啟動原生主機，直接讀取狀態並控制英雄。

[架構圖與資料流](docs/ARCHITECTURE.md) · [技能效果與移植結果](docs/EFFECT_MIGRATION.md) · [裝備效果](docs/ITEM_EFFECTS.md) · [初期技能審查](docs/SKILL_REVIEW.md) · [開始使用](#開始使用) · [設定位置](#設定位置) · [遊戲規則](#遊戲規則) · [鍵鼠操作](#鍵鼠操作) · [Python 介面](#python-介面) · [從 Git 建置](#從-git-建置)

## 目前功能

| 項目 | 內容 |
| --- | --- |
| 對局 | 上、中、下三路與野區，兩隊各五席。支援兵線推進、尾刀、經驗分享、防禦塔、兵營、主堡和勝負判定 |
| 英雄 | 15 位可選，每位包含被動與 QWER。新增納瑟斯、阿姆姆、卡薩丁、布里茨和維迦，詳見 [P3.4](docs/P3_4_REVIEW.md) |
| 技能查閱 | [引擎數值](引擎數值.html) 顯示 75 份正式技能與 35 份候選草案的 [V3 JSON 及流程圖](docs/EFFECT_SYSTEM_V3.md)。草案尚未開放選角 |
| 技能支援 | [V3 支援矩陣](docs/V3_SUPPORT.md) 列出正式驗證、已通過案例與待補機制。執行 `./run.ps1 support` 可產生可搜尋的離線報告 |
| 戰鬥 | 指定普攻、攻擊移動、前搖、投射物、指定技、範圍技、位移、控制、護盾與裝備效果 |
| 經濟與資源 | 76 件裝備及材料、購買與出售、回城、守衛、野怪、飛龍、巴龍、預示者和召喚物 |
| 視野與介面 | 隊伍視野、草叢、戰爭迷霧、小地圖、最後已知敵人位置、TAB 裝備記憶與隊友大絕就緒燈 |
| 執行模式 | 瀏覽器單局、原生主機多局、即時前台、觀戰、無畫面步進、存檔與回放 |

部分英雄特例、野區機制和商店內容仍有簡化。詳見[玩法差異](content/README.md#明確差異)。

## 開始使用

從 Git 取得原始碼後，先完成[建置](#從-git-建置)。已有 `play/` 發行檔時，可直接使用以下入口。

| 想做什麼 | 開啟檔案 |
| --- | --- |
| 用鍵鼠玩一局 | [啟動峽谷對戰.cmd](啟動峽谷對戰.cmd) 會以獨立 Chrome 或 Edge 設定檔開啟選角頁。進場後其餘九席由[內建 V2 規則控制器](rule_based_ai/controller.js)操作 |
| 手動測試引擎 | 選好英雄後，按右上角「練習模式」。其餘九席不會自動下指令，小兵、野怪和防禦塔照常運作。練習局不錄製回放 |
| 直接在瀏覽器玩 | [峽谷對戰.html](峽谷對戰.html) 使用 Web Worker 和 WebAssembly，每個視窗獨立執行一局。需要 WebGL 2、S3TC 與 Worker 支援 |
| 查閱目前打包的數值 | [引擎數值.html](引擎數值.html) 可查英雄成長、各級技能、道具配方、野怪與建築 |
| 邊玩邊跑背景對局 | [前台對戰與20場背景.cmd](前台對戰與20場背景.cmd) 由一個原生主機管理前台 1 局和背景 20 局 |
| 觀戰及切換場次 | [觀戰32場.cmd](觀戰32場.cmd) 在左下角選擇場次，用 Tab 切換觀察席 |

點左、右兩側的席位選陣營與位置，再從下方選英雄。「重新分隊」保留你的英雄和席位，其餘九席重新抽選。每場 5v5 十位英雄均不重複。點選同路對手已選的英雄會交換雙方英雄。一般對戰與練習場都沿用 [分路清單](client/roster.js)。

| 位置 | 開放英雄 |
| --- | --- |
| 上路 | 蓋倫、達瑞斯、納瑟斯 |
| 打野 | 易大師、菲艾、阿姆姆 |
| 中路 | 阿璃、拉克絲、卡薩丁、維迦 |
| 下路 | 艾希、伊澤瑞爾 |
| 輔助 | 雷歐娜、魔甘娜、布里茨 |

## 設定位置

遊戲數值放在 `content/`。改完後在倉庫根目錄執行 `.\run.ps1 release`，重新開啟遊戲。建置會產生 `play/` 下的執行檔與資料包，直接修改這些產物會在下次打包時被覆蓋。

### 英雄、技能與裝備

[英雄資料庫與陣容](content/README.md#英雄資料庫與陣容)分開管理。目前收錄 173 位英雄的 [LoL Wiki 基礎數值](content/README.md#英文-lol-wiki-基礎數值快照)。正式版目前可玩 15 位，每一局固定兩隊各五個席位。調整資料表的排列不影響英雄 ID。

| 想調整的項目 | 檔案 | 找這些欄位 |
| --- | --- | --- |
| 基礎血量、物攻、雙防與成長 | [champions.json](content/champions.json) | 用 `key` 找英雄。基礎值為 `hp`、`ad`、`armor`、`mr`，成長值以 `_up` 結尾 |
| 跑速、射程、攻速與普攻前搖 | [champions.json](content/champions.json) | `ms`、`range`、`base_as`、`as_ratio`、`windup`、`missile` |
| 滑鼠點選範圍 | [selection.json](content/selection.json) 和 [champions.json](content/champions.json) | 小兵與防禦塔的 `selection_radius`、`selection_height` 以及英雄的 `champion_heights` 在前者，英雄半徑在後者。詳見[點選設定](content/README.md#滑鼠點選範圍) |
| 技能消耗、冷卻、前搖與每級效果 | [abilities.json](content/abilities.json) | `spells` 依被動、Q、W、E、R 排列。`cost` 為魔力，`cd` 和 `cast` 為秒，幾何、位移和特殊段數依操作放在 `stats` 或 `basic_effects`，傷害類型、各級公式、控制、護盾與疊層放在 `effects`，持續地面區域由 `CreateArea` 建立 |
| 指定技能選得到誰 | [abilities.json](content/abilities.json) | `target_type` 為 `Unit` 時，`target_filter.team` 選陣營，`target_filter.kinds` 選物件類型。可填 `Minion`、`Structure` 等分組，或用 `Siege` 單獨指定砲車 |
| 價格、賣價、配方與屬性 | [items.json](content/items.json) | 用 `id` 找道具，修改 `cost`、`sell`、`recipe`、`stats`、`group`。35 件特殊裝備的觸發、冷卻與公式見 `effects`。打野夥伴共用規則見 [jungle.json](content/jungle.json) 的 `companion_effects` |
| 閃現、治癒、重擊、插眼 | [jungle.json](content/jungle.json) | 搜尋 `flash_`、`heal_`、`smite_`、`ward_` 開頭的欄位 |

例如，艾希的基礎跑速是 [champions.json](content/champions.json) 中 `key: ashe` 的 `ms`，目前為 325。出生時的加速由 [general.json](content/general.json) 的 `homeguard` 控制。要改艾希 W 的箭數和角度，找 [abilities.json](content/abilities.json) 的 `Volley`，修改 `stats.count` 和 `stats.angle`。每箭的傷害類型、基礎傷害和額外物攻係數在 `OnProjectileHit` 的 `Damage`。十位英雄的 50 個欄位皆有[效果定義](content/README.md#效果定義)。

### 兵線、地圖與資源

| 想調整的項目 | 檔案 | 找這些欄位 |
| --- | --- | --- |
| 初始金錢、被動收入、升級、回城與復活 | [general.json](content/general.json) | `gold`、`passive_gold`、`xp_start`、`xp_step`、`passive_from_ms`、`passive_every_ms`、`recall_ms`、`death` |
| 英雄與小兵視野 | [general.json](content/general.json) | `champ_sight`、`minion_sight` |
| 出兵時間、兵種、跑速與仇恨 | [lane.json](content/lane.json) | `first_wave`、`wave_intervals`、`wave_gap`、`minions`、`speed`、`aggro_range`、`help_range` |
| 建築、塔射程、塔皮、泉水 | [lane.json](content/lane.json) | `forts`、`turret_range`、`turret_as`、`plate_gold`、`fountain_range` |
| 野怪數值、拉脫、增益效果 | [jungle.json](content/jungle.json) | `monsters`、`soft_time`、`soft_heal`、`reset_grace`、`baron_time` |
| 龍魂、遠古龍、巴龍強化、召喚物 | [objectives.json](content/objectives.json) | `souls`、`elder_execute`、`baron_`、`merc_`、`mite_` |
| 召喚平台 | [lane.json](content/lane.json) 的 `assumptions.shop_radius` | 回血、回魔與交易共用隊伍出生點為圓心，半徑 1,150，依地圖樓梯估算。家園衛士移速效果另由 [general.json](content/general.json) 設定 |
| 出生點、路線、建築與營地座標 | [geometry.json](content/geometry.json) | 英雄泉水 `spawns`、主堡旁出兵點 `minion_spawns`、兵線路點 `paths`、建築 `forts` 與營地 `camps`。依 [rift-layout.json](client/assets/maps/rift-layout.json) 和 [rift-camps.json](client/assets/maps/rift-camps.json) 執行 [geometry.py](content/geometry.py) 重建 |
| 導航網格、場景、模型和圖示 | [地圖資源](client/assets/maps/) · [素材清單](client/ASSETS.md) | `rift-layout.json`、`rift-nav.bin`、`rift-nav.json`、`scene/`、`client/assets/models/` |

### 鏡頭、介面與啟動參數

| 項目 | 位置 | 目前設定 |
| --- | --- | --- |
| 英雄模型大小 | [champion-display.json](client/assets/models/champion-display.json) | 依英雄名稱調整 `model_scale`，選角畫面另乘 `preview_scale`。更新後執行 `.\run.ps1 package`，不影響戰鬥判定 |
| 遊戲鏡頭 | [client/view.js](client/view.js) 的 `PerspectiveCamera`、`cam()` | 垂直 FOV 40°、俯角 56°、距離 2306、瞄準高度固定為 0。選角預覽使用另一組數值 |
| 畫面解析度、移動插值 | [client/view.js](client/view.js) 的 `resize()`、[client/interpolate.js](client/interpolate.js) | 像素比例隨視窗調整。一般遊玩保留 5 份位置樣本，插值延遲 1.25 Tick |
| 電腦玩家 | [V2 入口](rule_based_ai/controller.js) · [席位與輸入](client/player-input.js) | 每 4 Tick（132 ms）決策一次，席位決定位置，玩家輸入層把 2D 操作轉為命令 |
| 英雄策略 | [策略清單](rule_based_ai/champions/index.js) · [範例](rule_based_ai/champions/ahri.js) | 每位英雄一個模組，設定出裝、升技順序、對戰與清兵動作 |
| 團隊戰術 | [隊伍狀態](rule_based_ai/team.js) · [支援與打野](rule_based_ai/macro.js) | 每場雙方各自管理集結、支援和守家。離線與原生前台共用同一份控制器 |
| 鍵盤、滑鼠、點選範圍 | [client/app.js](client/app.js) · [client/view.js](client/view.js) | `inputs()` 綁定鍵鼠，`issue()` 和 `order()` 送出指令，`hit()` 判定螢幕點選 |
| HUD、小地圖、商店、音效 | [hud.js](client/hud.js) · [rift.css](client/rift.css) · [audio.js](client/audio.js) | HUD 元件和資料顯示、樣式、音效事件 |
| 單局種子與瀏覽器 | [client/app.js](client/app.js) · [python/launch.py](python/launch.py) | 選角時按位置隨機分紅藍隊。用 `?seed=7001` 重現初始陣容，`?teams=fixed` 使用預設十人，`?teams=paired` 保留預設十人同路換邊 |
| 原生多局 | [python/multiplay.py](python/multiplay.py) 和對應的 CMD | `--worlds` 背景局數、`--threads` 背景執行緒數、`--seat` 初始席位、`--seed` 種子、`--rate` 背景速度 |

## 遊戲規則

需要改變判定流程時，從下列 Rust 模組開始。

| 規則 | 程式位置 |
| --- | --- |
| 世界時鐘、步進、指令入列與執行 | [clock.rs](sim-core/src/clock.rs) · [world.rs](sim-core/src/world.rs) · [commands.rs](sim-core/src/commands.rs) |
| 物件分組、交互能力、槽位與世代 | [catalog.rs](sim-core/src/catalog.rs) · [resolution.rs](sim-core/src/resolution.rs) · [arena.rs](sim-core/src/arena.rs) |
| 移動、攻擊移動、導航與碰撞 | [movement.rs](sim-core/src/movement.rs) · [navigation.rs](sim-core/src/navigation.rs) · [collision.rs](sim-core/src/collision.rs) |
| 普攻、投射物、傷害與控制結算 | [combat.rs](sim-core/src/combat.rs) · [projectiles.rs](sim-core/src/projectiles.rs) · [settle.rs](sim-core/src/settle.rs) |
| 技能施放、命中與效果 | [abilities.rs](sim-core/src/abilities.rs) · [spellbook.rs](sim-core/src/spellbook.rs) · [spell_effects.rs](sim-core/src/spell_effects.rs) |
| 兵線仇恨、求援、防禦塔 | [lanes.rs](sim-core/src/lanes.rs) · [forts.rs](sim-core/src/forts.rs) |
| 野怪、召喚物、召喚師技能、裝備 | [jungle.rs](sim-core/src/jungle.rs) · [summons.rs](sim-core/src/summons.rs) · [trinkets.rs](sim-core/src/trinkets.rs) · [equipment.rs](sim-core/src/equipment.rs) |
| 戰爭迷霧、裝備記憶與大絕燈號 | [sight.rs](sim-core/src/sight.rs) · [world.rs](sim-core/src/world.rs) |

## 鍵鼠操作

| 操作 | 鍵鼠 |
| --- | --- |
| 移動、指定普攻 | 箭頭代表右鍵移動，劍代表右鍵指定攻擊，劍尖是點擊位置。射程外會先追擊。按住右鍵移動可更新目的地 |
| 選取範圍 | 按 V 或左下角「選取 V」切換，預設關閉。紅色實線是敵兵，藍色虛線是友兵。金色菱形標出右鍵目標，金色區域扣除會選到其他敵人的位置。只顯示目前可見的單位，不改動指令 |
| 攻擊移動、停止 | A 再按左鍵，S 或 H 停止 |
| 升級與施法 | Ctrl 加 Q、W、E、R。直接按技能鍵朝游標施放。指定技先把游標移到目標。Shift 加技能鍵預覽 |
| 蓄力、再施放 | 菲艾 Q 按住蓄力並放開。拉克絲 E、阿璃 R 等可再按一次 |
| 召喚師技能 | 一般為 D 閃現、F 治癒。打野為 D 重擊、F 閃現 |
| 守衛與道具 | 4 放置守衛或使用預示者之眼。1、2、3、5、6、7 使用背包欄位。P 開啟商店，左鍵雙擊或右鍵單擊裝備與合成材料即可購買 |
| 鏡頭 | Y 切換鎖定，空白鍵回到英雄，中鍵拖曳。小地圖左鍵看位置、右鍵移動 |
| 回城、暫停、接手 | B 回城，Esc 開啟選單，按住 Tab 點選其他席位 |
| 練習模式專用 | L 升一級（最高 18 級），G 加 1,000 金幣。按 T 後左鍵點場地或小地圖瞬移，右鍵或 Esc 取消。工具只作用於目前接手的英雄 |
| 儲存與載入 | 單局選單儲存 `.rift` V3，回選角頁後載入。回放可換視角和速度。同 R 與規則指紋的回放可跨建置驗證 |

## Python 介面

[PlayerAdapter](player_adapter/README.md) 提供單局與多局的玩家視角、2D 座標選取及延遲操作。從倉庫根目錄使用 `from player_adapter import PlayerAdapter` 和 `from python.rift import Host`。已打包的原生主機與資料表放在 `play/`。

[Host](python/rift.py) 管理原生程序，預設 12 條工作執行緒，可用 `threads` 覆寫。每個 World 獨立推進。原生 LSB 5.0 支援 [PlayerAdapter 的批次矩陣](player_adapter/README.md)，Chrome 單局仍使用 Worker 與 WASM。`host.tick_ms` 為 33，`world.tick` 是下一個待執行的 Tick。`step_ticks` 每次推進 1～3,600 Tick，`observe` 只讀取狀態。範例推進 4 Tick，共 132 ms。詳見[席位、指令與觀測格式](protocol/README.md)。

從 `python/` 目錄執行下例。席位 0 至 4 是藍隊，5 至 9 是紅隊。各隊依序為上路、打野、中路、下路、輔助。R007 起，上路為 0、5，打野為 1、6。R006 及更早的回放按規則版本拒絕載入。英雄類型編號與席位編號獨立。

```python
from rift import Host

with Host.published(threads=1) as host:
    world = host.create([7001])[0]
    move = world.command(0, "Move", point=(0, 0))
    frame = host.step_ticks([world], 4, [[move]], mask=1)
    print(world.tick, frame.seats[0, 0]["hp"])
```

原生 API 的 `host.info['roster']` 是預設十人陣容，`host.info['champions']` 是全部可玩英雄，`host.info['catalog_size']` 包含僅有數值的資料列。使用 `host.create([7001], roster="paired")` 或 `host.reset(world, 7001, roster="paired")` 可依各局種子的低 32 位分隊，結果與瀏覽器 `?teams=paired` 相同。也能直接傳入十席英雄清單。命令列規則對戰可在 `node reference/controller.cjs` 的參數後加 `--paired`。

## 從 Git 建置

只需這個倉庫。Windows x64 請先安裝 Rust stable MSVC、Windows SDK、Node.js 24 以上與 Python 3.12 以上。從倉庫根目錄執行下列 PowerShell 命令。第一次需要網路下載 Cargo 套件、TypeScript 和 Three.js 附加模組。建置完成後可離線遊玩。

```powershell
rustup target add wasm32-unknown-unknown
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\run.ps1 package
.\啟動峽谷對戰.cmd
```

[run.ps1](run.ps1) 的 `package` 會建置 Windows 原生主機、WASM 和本機瀏覽器資料包，核對版本、地圖與玩家輸入。`release` 另執行完整回歸套件。以 `ENGINE_PYTHON` 指定其他 Python 執行檔。若只需 Rust 核心，可用 `cargo build --release --locked -p sim-host` 和 `cargo build --release --locked -p sim-web --target wasm32-unknown-unknown`。

[地圖與美術資源](client/ASSETS.md) 已存放在 `client/assets`，沿用工作區提供的 Web-LOL 素材。建置和遊戲都不需要下載 Web-LOL。原始碼倉庫不含 `play/` 建置產物。請保留 `play/`、`client/` 和入口 HTML 的相對路徑。舊存檔或回放需要相符的規則版本。

## 版本與相容性

[version.json](version.json) 指定發行目標。R 表示模擬規則，A 表示 PlayerAdapter 公開 API，B 表示正式建置序號。本機配套與各項摘要列於 `play/version.json`。詳見[版本規則與發行流程](docs/VERSIONING_COMPATIBILITY_PROPOSAL.md)及[通訊與存檔格式](protocol/README.md)。
