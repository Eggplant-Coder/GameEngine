# 峽谷對戰

這是 Windows 本機的 5v5 模擬器。對局由 Rust 執行，原生主機和瀏覽器使用同一份規則與資料。地圖、角色模型、圖示、動作和既有控制器來自專案中提供的 Web-LOL。玩法資料使用英文版 [League of Legends Wiki](https://wiki.leagueoflegends.com/en-us/Ashe) 的召喚峽谷條目。

[第一版驗收報告](reports/ACCEPTANCE.md) · [測試方法和重跑命令](reports/PROTOCOL.md) · [數值與玩法差異](content/README.md)

首次複製後先看[從 Git 建置](#從-git-建置)。

## 直接玩

| 入口 | 執行內容 |
| --- | --- |
| [啟動峽谷對戰.cmd](啟動峽谷對戰.cmd) | 在獨立瀏覽器設定檔開啟單局，保留 GPU 加速和瀏覽器預設合成。關閉視窗即結束。 |
| [峽谷對戰.html](峽谷對戰.html) | 直接在本機開啟 5v5 選角。需要 WebGL 2、S3TC、WASM 和 Worker。首次載入會預熱模型與地圖。 |
| [前台對戰與20場背景.cmd](前台對戰與20場背景.cmd) | 一個原生程序執行 21 場。一席用鍵鼠，其他九席沿用提供的控制器。背景 20 場使用固定指令做負載。 |
| [觀戰32場.cmd](觀戰32場.cmd) | 同一程序執行 32 場，在左下角切換觀戰場次。可用 Tab 切換觀察席，保留所選隊伍的視野限制。 |
| [引擎數值.html](引擎數值.html) | 查詢英雄、分級技能、裝備配方、野怪和建築的數值與來源。 |

建議從專用啟動器開始。舊版 CMD 停用 DirectComposition，曾在 Windows 的 Chrome 遊戲視窗出現右上角黑框及約 25 FPS。恢復預設合成後，實機對照中黑框消失，顯示回到 60 FPS。已開啟的舊視窗需關閉再重新啟動，重新整理分頁無法更換程序參數。

多開啟動器會核對執行檔、規則和協議，使用 `play/sim-host.exe`。請保留整份倉庫的相對路徑。直接開啟 HTML 會讀取 `play/` 和 `client/`。原生多開使用 Python、NumPy 與 psutil。遊玩不需要 CUDA 或模型權重。

| 操作 | 鍵鼠 |
| --- | --- |
| 移動、指定普攻 | 右鍵點地或敵人。按住右鍵移動可更新目的地 |
| 攻擊移動、停止 | A 再按左鍵，S 停止 |
| 升級與施法 | Ctrl 加 Q、W、E、R。直接按技能鍵朝游標施放。指定技先把游標移到目標。Shift 加技能鍵預覽 |
| 蓄力、再施放 | 菲艾 Q 按住蓄力並放開。拉克絲 E、阿璃 R 等可再按一次 |
| 召喚師技能 | 一般為 D 閃現、F 治癒。打野為 D 重擊、F 閃現 |
| 守衛與道具 | 4 放置守衛或使用預示者之眼。1、2、3、5、6、7 使用背包欄位。P 購買與出售 |
| 鏡頭 | Y 切換鎖定，空白鍵回到英雄，中鍵拖曳。小地圖左鍵看位置、右鍵移動 |
| 回城、暫停、接手 | B 回城，Esc 開啟選單，按住 Tab 點選其他席位 |
| 儲存與載入 | 單局選單儲存 `.rift`，回選角頁後載入。回放可換視角和速度。版本不符時拒絕播放 |

## 原生主機與批次操作

從倉庫根目錄執行以下 PowerShell 指令。第一行是 20 場、200 席的短範例。第二行跑 32 場無畫面 60 秒。第三行從第 6 席開始操作紅隊達瑞斯，並在背景推進 20 場。

```powershell
.\.venv\Scripts\python.exe -B python\example.py
.\.venv\Scripts\python.exe -B python\multiplay.py headless --worlds 32 --threads 4 --seconds 60
.\.venv\Scripts\python.exe -B python\multiplay.py play --worlds 20 --seat 6
```

每局每秒遊戲時間固定 60 刻。背景 `--rate` 只設定每秒牆鐘推進多少秒遊戲時間。預設 1.06，0 表示不限制加速。前台保持原速。32 場的 1,920 刻、256 決策步與 2,560 席位觀測分別是 32 × 60、32 × 8、32 × 8 × 10。

## 檔案位置

| 要做的事 | 從這裡開始 |
| --- | --- |
| 查閱或修改英雄、技能和裝備 | [內容編輯與已知差異](content/README.md) 和 [資料包版本](play/version.json) |
| 修改移動、視野、戰鬥或多方結算 | [World](sim-core/src/world.rs)、[視野](sim-core/src/sight.rs)、[戰鬥](sim-core/src/combat.rs)、[結算](sim-core/src/resolution.rs) |
| 多開、控制席位、取得觀測 | [單程序主機](sim-host/src/lib.rs)、[原生應用](play/sim-host.exe)、[Python 範例](python/example.py)、[批次介面](protocol/README.md) |
| 調整 WebGL、輸入或顯示 | [玩家介面](client/app.js)、[鏡頭和場景](client/view.js)、[WASM 工作執行緒](client/worker.js)、[原生連線](client/live.js) |
| 查閱正確性和效能 | [案例索引](reports/EVIDENCE.md)、[量測程序](reports/PROTOCOL.md)、[驗收摘要](reports/ACCEPTANCE.md) |

## 存檔與回放

單局按 Esc 暫停後儲存指令，從選角頁載入同版本的 `.rift`。可以先用本機測試產生的 `reports/player-sample.rift` 看鍵鼠操作，或選 本機完整對局 `reports/v3-dev/7001.rift`。透過 Tab 切換觀察席，左下角可以調速。混合多開的原生前台用 Esc 控制前台暫停，背景不受影響。原生的批次快照和錄製檔屬於主機管理 API，格式見[資料介面](protocol/README.md)。

## 從 Git 建置

使用 Windows x64、Rust stable MSVC、Windows SDK、Node.js 24 以上、Python 3.12 以上。以下命令都在本倉庫根目錄執行。首次準備依賴需要網路，遊戲本身離線執行。

```powershell
rustup target add wasm32-unknown-unknown
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\run.ps1 release
```

也可用 `uv venv --python 3.12 .venv` 和 `uv pip install --python .venv\Scripts\python.exe -r requirements.txt`。已經有環境時建置可指定 `-Python`，啟動器可用 `ENGINE_PYTHON` 指定解譯器。若要測試兩個頁面能否只靠本倉庫載入，需安裝 Chrome，並在發行建置後執行以下命令。

```powershell
.\.venv\Scripts\python.exe -m pip install -r requirements-test.txt
.\.venv\Scripts\python.exe -B tools\portable_test.py
```

`release` 取得鎖定的依賴，建置 x64 與 WASM、執行測試、打包並校驗。Git 保留來源與素材，略過 `play/`、`target/`、虛擬環境和快取。新複製的倉庫請先完成發行建置，再開 HTML 或 CMD。

- `client/assets/maps/scene/` 包含離線地形、紋理、建築和小地圖分塊。`client/assets/maps/` 下的導航格與布局也供 Rust、參考測試和幾何匯入共用。
- `client/assets/` 另含模型、圖示、字型和音效。`client/vendor/` 保留打包需要的 Web-LOL 原始模組及 Three.js，來源說明見 [素材清單](client/ASSETS.md)。
- 驗證已建置的內容可執行 `.\.venv\Scripts\python.exe -B tools\verify_content.py`。案例與歷史報告在 `reports/`，舊測試的 JSON、回放和截圖不包含在 Git。舊 1v1 是外部專案，僅舊版相容測試和歷史報告核對會使用它。歷史測試鎖定搬移前的檔案指紋，請用新版的 `release` 和 `verify_content.py` 驗證新建置。
