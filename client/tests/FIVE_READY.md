# 五位新英雄的練習與技能對照

[離線練習場](../ready-five/arena.html)　·　[25 招對照室](../ready-five/index.html)　·　[逐招測試紀錄](../ready-five/evidence.json)　·　[原十位的對照室](roster/index.html)

五位英雄已通過 [P3.3 共同預驗](../../docs/P3_3_REVIEW.md)，並於 [P3.4](../../docs/P3_4_REVIEW.md) 加入正式名錄。[一般對戰](../../峽谷對戰.html) 可選十五位，練習模式從一級開始。此頁的六級練習保留固定十席，兩個入口共用正式版的規則、WASM 和模型。

## 怎麼試

1. 在練習場兩側選席位，按「進入練習場」。開局等級 6，Q、W、E、R 各有 1 級，中路有一名待命敵人。右鍵移動或攻擊，按住 Shift 再按技能鍵可預覽方向與範圍。
2. 練習工具提供 T 瞬移、L 升級、G 加金幣。按住 Tab 可以換席。按 Esc 可以重開或回選角。這個入口不會開啟 AI 代打、連線觀戰或儲存正式回放。
3. 對照室支援 P、Q、W、E、R 選招及方向鍵切換。「載入 Riot 示範」才會連線播放。「對齊關鍵幀」會暫停兩側，停在同一施法階段。可用半速或四分之一速看短暫的接觸動作。右上角能直接選這位英雄進入練習場。

| 英雄 | 技能契約 | Client 場景 | 官方影片 | 本機影格 | 官方說明 |
| --- | --- | --- | --- | --- | --- |
| [納瑟斯](../ready-five/arena.html?hero=nasus) | 5/5 | 5/5 | 5 | [五招](../ready-five/nasus.webp) | [Riot](https://www.leagueoflegends.com/zh-tw/champions/nasus/) |
| [阿姆姆](../ready-five/arena.html?hero=amumu) | 5/5 | 5/5 | 4 | [五招](../ready-five/amumu.webp) | [Riot](https://www.leagueoflegends.com/zh-tw/champions/amumu/) |
| [卡薩丁](../ready-five/arena.html?hero=kassadin) | 5/5 | 5/5 | 4 | [五招](../ready-five/kassadin.webp) | [Riot](https://www.leagueoflegends.com/zh-tw/champions/kassadin/) |
| [布里茨](../ready-five/arena.html?hero=blitzcrank) | 5/5 | 5/5 | 5 | [五招](../ready-five/blitzcrank.webp) | [Riot](https://www.leagueoflegends.com/zh-tw/champions/blitzcrank/) |
| [維迦](../ready-five/arena.html?hero=veigar) | 5/5 | 5/5 | 4 | [五招](../ready-five/veigar.webp) | [Riot](https://www.leagueoflegends.com/zh-tw/champions/veigar/) |

## 逐招觀察

每列三張畫面，T 是從該測試場景起算的模擬步數，每步 33 毫秒。下列時間只適用於固定等級、目標與距離的測試。遊戲中的特效跟隨可見施法、飛行物、區域和命中事件。

| 對照 | 實測重點 |
| --- | --- |
| [納瑟斯 P](../ready-five/index.html#nasus-P) | 先承受攻擊，T32 普攻後回血。吸血微光只在生命實際回升時顯示。 |
| [Q](../ready-five/index.html#nasus-Q) | T1 強化武器，T15 下一擊落下，杖頭、揮擊軌跡和命中光分開處理。 |
| [W](../ready-five/index.html#nasus-W) | T9 施放。目標出現十字光及符文，緩速結束時移除。 |
| [E](../ready-five/index.html#nasus-E) | T9 落點預警，T17 首次傷害，T48 再次傷害。己方邊緣用綠圈，敵方用紅圈。 |
| [R](../ready-five/index.html#nasus-R) | T8 變身，換上原皮 R 貼圖。半徑 80 增至 104，生命上限增加 300，範圍跟隨角色。 |
| [阿姆姆 P](../ready-five/index.html#amumu-P) | T10 普攻掛詛咒，T38 以 E 觸發兩筆傷害。 |
| [Q](../ready-five/index.html#amumu-Q) | T9 繃帶飛出，T21 命中後阿姆姆移向敵人，繃帶連接頭部和目標。 |
| [W](../ready-five/index.html#amumu-W) | 開啟水圈後造成三次傷害，T47 再按 W 取消。依公開區域顯示，不依賴一般的施放事件。 |
| [E](../ready-five/index.html#amumu-E) | T9 近身命中，檢查繃帶、轉身及沙塵散去的順序。 |
| [R](../ready-five/index.html#amumu-R) | T9 出現金色範圍並命中，暈眩和詛咒分別按目標狀態維持。 |
| [卡薩丁 P](../ready-five/index.html#kassadin-P) | 無魔攻的拉克絲一級 Q，80 × 0.9 ÷ 1.35135 約為 53.28 傷害，未額外出現魔法護盾。 |
| [Q](../ready-five/index.html#kassadin-Q) | 起手先獲得 80 點魔法護盾，T9 法球飛出，T23 命中。 |
| [W](../ready-five/index.html#kassadin-W) | 原皮 Spell2 負責啟動，下一擊用 Attack1 右手揮刀，T13 產生兩筆傷害。 |
| [E](../ready-five/index.html#kassadin-E) | T9 前方扇形攻擊造成傷害和緩速，波前沿施法朝向展開。 |
| [R](../ready-five/index.html#kassadin-R) | T9 從原點消失並在落點出現，實測位移 434，疊加一層。 |
| [布里茨 P](../ready-five/index.html#blitzcrank-P) | 使用一級布里茨承受攻擊，跨過門檻產生護盾，再次受擊後消失。 |
| [Q](../ready-five/index.html#blitzcrank-Q) | T9 開掌飛出，T23 命中。鋼索跟隨手腕，收拳跟隨目標回拉。 |
| [W](../ready-five/index.html#blitzcrank-W) | 起步加速、跑步和速度線，結束後自身緩速。原皮 Spell2 指向同一份抓取動作，跑步期間不重播抓取。 |
| [E](../ready-five/index.html#blitzcrank-E) | 先強化雙拳，T19 再擊飛，血條隨目標一起升降。 |
| [R](../ready-five/index.html#blitzcrank-R) | T14 普攻掛雷，T45 落雷，T82 主動群體放電並沉默。另測連續掛雷與缺少傷害事件。 |
| [維迦 P](../ready-five/index.html#veigar-P) | T16 法球命中英雄，魔攻增加 1，確認增益閃光。 |
| [Q](../ready-five/index.html#veigar-Q) | 同一顆法球在 T14、T20 擊中不同英雄，合計增加 2 點魔攻。 |
| [W](../ready-five/index.html#veigar-W) | 先出現落點和碎粒，隕石在末段下墜，T38 落地與傷害對齊。 |
| [E](../ready-five/index.html#veigar-E) | 先預警，再升起五根柱子。圈內敵人走至邊界，T51 才受到暈眩。 |
| [R](../ready-five/index.html#veigar-R) | T9 鎖定後發射，觀察大型法球與拖尾，T23 命中。 |

**對照限制**　五組影格共 75 張。25 段本機無聲影片從 2560 × 1440 的實際練習畫面擷取焦點區，輸出 1024 × 576、60 fps。影片長度涵蓋關鍵階段，長時間效果可能在結束前就循環。22 段官方串流已核對播放和時間點。阿姆姆、卡薩丁、維迦的被動在本機英雄索引中沒有獨立影片，以事件與數值檢查為主。

官方影片與現行原皮的版本、鏡頭、目標和隊伍不同。較明顯的差異有納瑟斯 E 的敵我邊框、卡薩丁 W 的刀光、布里茨 E／R 的電流顏色及維迦 W 的光束寬度。粒子以本機原皮的系統、貼圖、網格及顏色曲線為基礎，Client 負責排布、混合、透明度和時間。80–90% 是視覺目標，不能從 25/25 的測試結果推得。

## 資料與重測

- [原皮資料](../assets/ready-five/)含 5 份 GLB、56 個動作條目、30 張圖示，以及 111 組粒子系統、803 個發射器。原始 GLB 和瀏覽器用的壓縮副本都保留。轉換器沿用 Practice 的骨架和縮放慣例，新增 SKN v2、[舊版 ANM](https://wiki.leaguetoolkit.dev/reference/file-formats/anm/) 和重名關節處理。納瑟斯 R 的貼圖取自原皮 Avatar 的 override_base。
- [練習設定](../ready-five/practice-data.js) 指定陣容，呼叫升級、學習技能及瞬移操作。納瑟斯、阿姆姆、卡薩丁與布里茨在藍方，維迦在紅方中路。圖庫的原始五人預驗錄影僅供視覺比對。
- 影片和影格只供檢視，切換解析度無須重製模型。

在 `engine` 目錄執行下列檢查。先完成一般遊戲建置。只有重建原始素材才需要本機遊戲安裝。

```powershell
node --test --test-reporter spec client/tests/*.test.cjs
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_five_assets.py --check
.\.venv\Scripts\python.exe -B -X utf8 client/tests/build_five_preview.py --check
.\.venv\Scripts\python.exe -B -X utf8 client/tests/five_browser.py --check --hd
.\.venv\Scripts\python.exe -B -X utf8 client/tests/five_browser.py --play --hd
.\.venv\Scripts\python.exe -B -X utf8 client/tests/check_gallery.py --five
.\.venv\Scripts\python.exe -B -X utf8 client/tests/check_gallery.py --five --references
```

執行 `build_five_preview.py` 可同步六級練習場頁面與開場設定。用 `five_browser.py --hd` 更新影格與實測紀錄，用 `record_five.py` 重錄影片。影片檢查使用工作區現有的 FFmpeg。
