# 十五位英雄的技能音效

[原十位的 50 招](roster/index.html#ahri-Q) 和 [新增五位的 25 招](../ready-five/index.html#nasus-Q) 都可以離線試聽。按下「試聽音效」會從頭播放目前這招。切換英雄或技能後，試聽開關保持原狀。選擇暫停、變速、重播或關閉音效，聲音會跟著本機影片。離線試聽不會連到官方影片，也不需要網路。實戰沿用場內音效按鈕。

## 素材範圍

原皮的 `skin0.bin` 指定各英雄 `Base_SFX` 的事件與音訊庫。只取技能需要的 WEM，包括強化攻擊、不同命中對象、循環和收尾。不收台詞、音樂、表情或回城聲。艾希攻擊英雄時的被動與普攻共用原廠命中事件。一般普攻與尾兵另見 [WORLD.md](WORLD.md)。[來源清單](../assets/audio/skills/sources.json) 逐檔記錄來源庫、媒體編號、取樣數與 SHA-256。

626 個 WEM 包括原十位的 489 份與新五位的 137 份。封包保留 RIFF 原始內容，放在十五個能由 `file://` 離線載入的 JavaScript 檔案。程式執行時不需要遊戲安裝目錄、外部解碼程式或背景服務。瀏覽器無法啟用技能模組時，沿用原先可播放的 17 招，每招保留一個 WAV 備援。先前額外存放的 22 個 WAV 副本仍可在 Practice 找到。WEM 模組已啟用時，同一招不會再疊播舊 WAV。

| 英雄 | WEM 數量 | 核對重點 |
|---|---:|---|
| 艾希 | 41 | 專注滿層、強化箭、散射、鷹靈抵達視野區與大絕命中 |
| 蓋倫 | 44 | 回復開始與受傷停止、強化普攻、旋轉命中與結束、大絕處決 |
| 易大師 | 51 | 雙重打擊材質、分段命中、冥想完成或中斷、跑速增益 |
| 阿璃 | 61 | Q 去回程分開計算首次命中，回到身邊才播接球，W 收尾，R 連續位移 |
| 雷歐娜 | 64 | 隊友觸發日光、盾擊、W 命中或落空、E 飛行與跟進 |
| 伊澤瑞爾 | 41 | 施法、彈道、命中與 W 印記引爆 |
| 達瑞斯 | 49 | 滿層、Q 內外圈、W 強化攻擊、E 拉回、R 命中與處決分開 |
| 菲艾 | 69 | 護盾起訖、Q 蓄力和衝刺、三環、R 追擊與落地 |
| 拉克絲 | 51 | Q 分別定身和解除，W 去回護盾，E 飛行、區域和引爆，R 光束 |
| 魔甘娜 | 18 | Q 命中、W 地面效果、黑盾起訖、鎖鏈離開範圍與二段命中 |
| 納瑟斯 | 39 | Q 強化命中、W 緩速、E 地面火焰、R 變身與解除 |
| 阿姆姆 | 27 | Q 繃帶、W 開關光環、E 和 R 的命中 |
| 卡薩丁 | 33 | Q 護盾和飛彈、W 強化斬擊、E 脈衝、R 位移 |
| 布里茨 | 19 | 低血量護盾、飛拳、加速、擊飛、延遲落雷與主動範圍攻擊 |
| 維迦 | 19 | Q 穿透兩人、W 落地、E 延遲生效與解除、R 追蹤 |

75 個實戰場景中，68 招有自己的音效。另 7 個被動沿用觸發來源的聲音。

* 艾希對英雄的冰霜射擊與普攻共用原廠 `AsheBasicAttack_OnHit` 的三個 WEM，不會再疊一層 WAV。小兵、野怪與尾兵仍走原有播放流程。四個舊事件（`FrostArrow` 三個階段與 `AsheCritChanceReady`）在這版原皮事件庫指向未收錄的物件，列在清單的 `unresolved`。
* 伊澤瑞爾的疊層沿用造成命中的那一招。魔甘娜觸發回復時沿用造成傷害的技能聲。兩者原皮事件庫沒有獨立被動 Play 事件。

* 納瑟斯的吸血、阿姆姆的詛咒、卡薩丁的魔法減傷和維迦的疊層沒有獨立原皮被動事件。卡薩丁的示範保留敵方拉克絲 Q 的聲音，其他示範沿用本人的普攻或技能命中。
* 阿姆姆 E、R 的原皮清單中兩筆 OnHit 沒有對應事件。打包工具改為比對原皮粒子檔與音效庫共同指向的 Tantrum_hit、CurseoftheSadMummy_hit 和 CurseoftheSadMummy_hitlocation。

## 解碼與時序

[WEM 讀取器](../wem.js) 在背景 Worker 讀取 RIFF、還原 Vorbis 封包的視窗位元、合併共用設定並建立暫時的 Ogg 頁面。[播放端](../spell-audio.js) 用 Web Audio 非同步解碼到 44.1 kHz 浮點緩衝區，再依 WEM 取樣數移除尾端補齊。準備完成即結束 Worker，對局中保留約 12.45 MB 壓縮封包，不用臨時重新組裝。資料不會轉成 Opus 或重新有損編碼。最多同時解碼三段，先處理即將播放的請求。解碼快取上限 32 MiB。正在播放的聲道、封包與瀏覽器本身的記憶體另計。

[事件判定](../spell-cues.js) 使用玩家看得到的畫面時間、施放姿勢、已確認的出手與命中、飛行物、狀態和區域。目標代次、視野消失和回放重設會影響判定。預讀音檔不會觸發播放。特別是公開的 `Hit` 事件沒有逐次施法識別碼，同一目標同時受到多個效果時，歸因有侷限。看不到確切命中時不把飛行物消失當成命中。

音量、音高、部分循環點、淡入淡出和延遲取自音效庫。播放端額外處理與鏡頭的距離、多人重疊音量、播放上限和同一畫格的重複命中。變體依序輪替。這是本機 Client 的混音，沒有原版完整的聲音匯流排、動態參數或遊戲內混音器。

## 本機驗收紀錄

本次測試使用 Windows、RTX 3070 與 Chrome 159。直接交給瀏覽器解碼的六個阿璃 Q 的 WEM 樣本皆回報 `EncodingError`。改由 Client 還原封包後，全部 626 份的取樣數及聲道均符合原始檔，與獨立解碼的 vgmstream 參考訊號相比，最大相對均方根誤差為 1.83 × 10⁻⁷。這項測試在套用播放音量、音高或淡出前比較 PCM。沒有用逐次轉錄的音檔作為播放來源。

[十五位英雄的音效包](../assets/audio/skills/) 共 14,328,468 bytes。包括原始 WEM、離線傳輸字串、共用檔頭、來源雜湊、變體、延遲與混音屬性。另把 17 個舊技能 WAV、音效播放程式和試聽事件資料一起計算，合計約 17.46 MB，低於 20 MB。進場時的 12,447,510 bytes 壓縮封包只存放在記憶體中。

### 十五位版本

完整 75 個場景均已驗證播放，另用對照室逐一試播新增的 25 段。用 `benchmark_skill_audio.py --order B --warm 6 --seconds 30` 跑 2560 × 1440 團戰，載入全部 626 段，對戰仍為 5 對 5。平均 60.00 FPS，P99 畫格間隔 20.1 ms，每幀音效主執行緒平均 0.075 ms。含暖機共啟動 589 個 WEM 播放節點，沒有略過、逾時、搶占或解碼錯誤。此輪僅量新版，下列新舊比較保留原十位版本的測量條件。

### 原十位版本的同頁交替比較

使用 `benchmark_skill_audio.py --uncapped --paired`。同一頁連續兩場，調換新舊播放順序，每 5 秒切換一次。每段開頭 250 ms 不計入幀率，兩組在相同時間區段各看到 163 次釋放或引導事件。下表採總畫格數除以總時間。為了降低單次卡頓的影響，另列 12 段各自第 99 百分位畫格間隔的中位數。

| 項目 | 舊版 WAV | WEM |
|---|---:|---:|
| 平均 FPS | 133.38 | 133.09 |
| 每幀音效主執行緒成本 | 0.0306 ms | 0.0602 ms |
| 各段 P99 畫格間隔的中位數 | 12.80 ms | 13.55 ms |

兩輪含暖機共啟動 1,219 個 WEM 播放節點。背景預讀與同畫格去重後，零解碼錯誤、零過期丟棄、零搶占。相同來源、事件和時間點的重複單次命中合併了 159 次。最多同時有 55 個聲道，包含淡出中的尾音。每段的 FPS 仍受 CPU、GPU 及其他程式負載影響。差異無法直接推論到所有電腦或隊伍組合。

### 原十位版本的 60 Hz 對戰

用 `benchmark_skill_audio.py --order AB` 分別開啟新頁，各暖機 10 秒再量 60 秒。舊版和新版平均都是 60.00 FPS，P99 畫格間隔分別為 22.8 和 23.0 ms。新版主執行緒音效處理平均每幀 0.098 ms，舊版為 0.040 ms。含暖機的新版 1,074 次啟動中，沒有解碼錯誤、逾時、搶占或強制截短淡出。從發出播放請求到建立播放節點，中位數 2.1 ms，P95 為 18.0 ms。這兩個數值沒有計入硬體輸出延遲。音訊準備與場景載入並行，在此次新頁測得 334 ms。

## 重現檢查

在 `engine` 目錄使用現有的環境。在瀏覽器裡遊玩或試聽不需要這些工具。

```powershell
node --test --test-reporter spec client/tests/*.test.cjs
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/build_skill_audio.py --check
..\.cuda\Scripts\python.exe -B -X utf8 client/tests/check_wem.py --vgmstream $decoder
.\.venv\Scripts\python.exe -B -X utf8 client/tests/skill_audio_browser.py
.\.venv\Scripts\python.exe -B -X utf8 client/tests/skill_audio_gallery.py
.\.venv\Scripts\python.exe -B -X utf8 client/tests/benchmark_skill_audio.py --order ABBA
.\.venv\Scripts\python.exe -B -X utf8 client/tests/benchmark_skill_audio.py --uncapped --paired
```

- [打包工具](build_skill_audio.py) 的 `--check` 會重新讀取本機安裝目錄，逐檔核對傳輸內容。省略此參數可重建音效包。兩種編碼設定已隨程式保存。需要重新展開共用檔頭時，將 [ww2ogg 0.24](https://github.com/hcs64/ww2ogg/releases/tag/0.24) 的執行檔路徑傳入打包工具的 `--ww2ogg` 選項，將該版 `packed_codebooks_aoTuV_603.bin` 放在執行檔旁。
- [波形檢查](check_wem.py) 的 `$decoder` 指向 [vgmstream-cli r2168](https://github.com/vgmstream/vgmstream/releases/tag/r2168)。使用浮點 PCM，未做正規化。省略整個 `--vgmstream` 參數時只核對封包與瀏覽器解碼長度。相對誤差為差值的均方根除以參考波形的均方根。
- [播放測試](skill_audio_browser.py) 實際跑 75 個技能，核對 Web Audio 節點與顯示時間。加入 `--write` 只更新 [原十位試聽時間點](roster/audio-cues.js) 和 [新五位試聽時間點](../ready-five/audio-cues.js)。聲音與對戰共用，沒有另存 75 份配音影片。
- [效能測試](benchmark_skill_audio.py) 使用相同的 1440p 團戰、種子 7001、固定出場名單、10 秒暖機與 60 秒取樣。A 使用既有 WAV 路徑，B 啟用 WEM，兩組都開啟普攻、金幣聲與場景音。測量範圍為該電腦與測試場景。排程時間不含作業系統、音效卡及耳機輸出延遲。
- 格式參考 [vgmstream 的 Wwise Vorbis 讀取](https://github.com/vgmstream/vgmstream/blob/master/src/coding/vorbis_custom_utils_wwise.c)、[Xiph Vorbis 規格](https://www.xiph.org/vorbis/doc/Vorbis_I_spec.html)及 [Web Audio 解碼 API](https://developer.mozilla.org/en-US/docs/Web/API/BaseAudioContext/decodeAudioData)。共用檔頭使用 ww2ogg 的編碼設定，保留[授權聲明](../vendor/LICENSE.ww2ogg)。
