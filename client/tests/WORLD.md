# 普攻、尾兵、防禦塔與河道

[15 位英雄的尾兵對照](world/index.html#attacks)　·　[連續補兩隻小兵](world/index.html#last-hit)　·　[防禦塔](world/index.html#red-alert)　·　[河道野怪](world/index.html#dragon)

## 聲音怎麼分

- **出手**　正式十位與五位預驗英雄都有自己的原皮普攻音效。Client 收到已確認的 `BasicRelease` 才播出手聲。素材優先取普通攻擊的 `OnMissileLaunch`，沒有該事件時取 `OnCast`。取消揮擊不會播放。
- **阿璃**　[三秒試聽](world/ahri-attack.mp4)。普攻飛行聲在命中、飛行物消失或目標消失時，依原始停止事件線性淡出 100 毫秒。每一發各自處理，保留命中音與共用金幣聲。可參照 [Practice 的阿璃音效紀錄](../../../practice/web-lol-main/docs/AHRI-AA-AUDIO.md)。
- **命中**　只匹配同一攻擊者與目標代次的 `Hit`。近戰在出手當步命中。遠程另檢查可見飛行物、距離與時間，避免先播命中。公開的 `Hit` 沒有逐發識別碼，普攻和技能極接近且命中同一目標時，歸因仍有限制。
- **尾兵**　每位英雄使用同一份 [gold.wav](../assets/audio/last-hit/gold.wav)，播放音量固定 0.085。只在自己拿到正金額的 `LastHit` 時播放。同幀或間隔不到 85 毫秒的多筆入帳合併為一聲。附近隊友拿錢、只拿經驗、買賣裝備、被動收入、空揮及單純擊殺事件都不觸發。
- **音源**　從本機 `Common.wad.client` 的 `MISC_Gameplay_SFX` 音效庫找到 `Play_sfx_GoldAquisition_P_cast` 的[原始 661711436.wem](../assets/audio/last-hit/661711436.wem)。[轉檔紀錄](../assets/audio/last-hit/sources.json)保留原檔雜湊與 WAV 輸出資訊。採用完整一段，44,100 Hz、雙聲道、74,380 個取樣幀，約 1.69 秒。只用固定倍率轉成 PCM。相較第一份完整 WAV，振幅減半，降低 6.02 dB，音高、長度和普攻音量不變。
- **開關**　透過按鈕進入本機對局或練習時預設開音效。場內可關閉，同一頁面重新開始及換席會保留選擇。各音效跟隨畫面播放時鐘、暫停與倍速。

[普攻音效對應表](../assets/audio/attacks/manifest.js)和[逐檔來源](../assets/audio/attacks/sources.json)記錄本機各英雄的普通攻擊事件與分支。特別處理蓋倫、易大師、雷歐娜、達瑞斯、菲艾、納瑟斯、阿姆姆、布里茨的材質分支。參考 [Practice 的材質驗證](../../../practice/web-lol-main/docs/GAREN-AA-AUDIO.md)及英雄原皮的 armorMaterial。一般小兵使用 Flesh，藍方砲車、超級小兵與防禦塔使用 Stone，紅方砲車和超級小兵使用 Metal，紅 Buff 使用 Wood。沒有材質分支的英雄使用自己的普通命中音。

Riot 的[李星音效說明](https://www.leagueoflegends.com/en-us/news/dev/dev-modernizing-the-monk/)提及命中材質會影響普攻聲，[提摩音效說明](https://www.leagueoflegends.com/en-us/news/dev/dev-scouting-out-teemo/)則說明普攻、技能與造型的音效可能不同。這裡只核對原皮普通攻擊，沒有宣稱涵蓋所有造型、暴擊及強化攻擊。

## 金幣聲驗證

[玩家上傳的尾兵聲](https://www.youtube.com/watch?v=R3HCzWXDpk0)供聽感參考，實際使用本機遊戲檔。工作區的實戰錄影 `1135144122.mp4` 中有五次小兵出現 +14 或 +20 金幣，對應音效起點約為 14.147、79.057、101.360、123.971、160.937 秒。比對這段音效前 365 毫秒的波形一階差分，五處正規化相關係數為 0.351 至 0.589，其他時間的最高值為 0.091。這項檢查確認錄影混音中出現過該樣本，原版仍可能使用其他變體。錄影中的解說、背景音和其他音樂都未匯入 Client。

## 防禦塔與河道

- 敵塔鎖定自己的英雄後響起[原始警示音](../assets/audio/world/tower-alert.wav)。同一次鎖定只警示一次，每發保留充能、發射和命中。退出射程再進入可重新警示。塔打小兵不響個人警示。
- 紅塔 17 塊、藍塔 16 塊。使用地圖 GLB 的 Broken3 部件與各自的 Break3 骨架動畫，搭配爆光、煙塵及殘骸。只對畫面中已確認的摧毀播放。切換視角或重開不會補播歷史事件。
- 六種元素龍、遠古巨龍和預示者使用本機原皮 GLB。龍的普攻以原始增量軌疊回振翅動作。出生只呈現可攻擊後的進場部分，龍息是 Client 依下顎位置及實際命中繪製的短暫光效。河蟹沿用已有原皮，接上逃跑、水花、下沉及可見祭壇。
- [虛空幼蟲](world/index.html#grub)在八分鐘出土。影片中艾希依序擊殺三隻，練習模式再移到中路攻塔，讓小蟲實際出現。[逐幀測試摘要](world/grub.json)記錄擊殺、層數及兩套模型用到的動作。幼蟲有 67 根骨頭、四種攻擊。攻塔小蟲有 29 根骨頭、兩種攻擊，待機時 16 根牙齒與嘴唇骨頭跟隨父節點，使用原檔綁定姿勢。
- [事件音效資料](../assets/audio/world/sources.json)與[實測影片](world/index.html)可離線觀看。影片擷取自本機遊戲畫面，音軌依事件混入該項測試的音效。不是現場喇叭錄音。

## 物品圖示

[圖示總覽](world/items.png)由本機 HUD 讀取 76 件物品和 3 個飾品的 64 × 64 PNG。圖示驗證會檢查全部 79 個 ID 的原始檔案，並在正式及預驗版本各開一次商店，從狂戰士護脛的合成欄買入短劍，核對背包、快捷列與計分板。加上 `items_browser.py --write-preview` 可更新總覽。

## 重測方式

在 `engine` 目錄使用現有的 Python 環境。日常遊玩不需轉檔工具。

```powershell
node --test --test-reporter spec client/tests/*.test.cjs
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/restore_item_icons.py --check
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_rift_world.py --only models --check
.\.venv\Scripts\python.exe -B -X utf8 client/tests/items_browser.py
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/check_last_hit_audio.py --recording ../footage/1135144122.mp4
.\.venv\Scripts\python.exe -B -X utf8 client/tests/world_browser.py
.\.venv\Scripts\python.exe -B -X utf8 client/tests/record_world.py --check --stride 4
.\.venv\Scripts\python.exe -B -X utf8 client/tests/record_attacks.py --check
```

省略 `--recording` 及其路徑可只驗證 17 次影片尾兵聲的音量與時間。移除兩項錄影指令的 `--check` 可重錄影片，錄影用預設步長。只重錄幼蟲時使用 `record_world.py grub`。實測紀錄在 [attacks.json](world/attacks.json) 及 [last-hit.json](world/last-hit.json)。

重新驗證素材需本機遊戲檔和 [vgmstream-cli r2168](https://github.com/vgmstream/vgmstream/releases/tag/r2168)。下列指令中的 `$decoder` 指向該工具的執行檔。移除 `--check` 才會改寫對應的 Client 素材。

```powershell
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_last_hit.py --vgmstream $decoder --check
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_attack_audio.py --vgmstream $decoder --check
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_rift_world.py --vgmstream $decoder --check
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_world_effects.py --check
```
