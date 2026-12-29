<img src="assets/icon.svg" width="64" height="64" alt="">

# Helpful Drones

[English](README.md)

地震のあと、水につかった町、燃える倉庫。ドローン、クローラーロボット、無人艇で人を見つけ、助け出す。
オープンソースの救助シミュレーター。遊べて、操縦を学べて、救助ロボットの開発にも使える。すべて同じシミュレーションの上で動く。

![沈んだトラックの屋根にいる人へ、無人艇を寄せる](docs/pictures/flood.jpg)

| ![地震のあとの町を飛ぶ六発機](docs/pictures/town.jpg) | ![リアルモード：ドローンのカメラを見ながらロボットを操縦する](docs/pictures/quake.jpg) | ![ロボットの熱画像カメラに映る火](docs/pictures/thermal.jpg) |
|---|---|---|

## 遊ぶ

    make play

必要なもの：新しい [Rust](https://rustup.rs)、`godot` の名前で実行できる [Godot 4.8](https://godotengine.org/download)、Vulkan 対応のグラフィックス。
ビルドには数 GB のメモリが要る。`make play ON=ホスト名` なら Docker のある別のコンピューターがビルドし、手元に Rust は要らない。`local.mk` に `ON = ホスト名` と書いておけば、毎回そうなる。
`make dist` を実行すると、何もインストールせずに動く Linux 版と Windows 版ができる。

**F** で次の手順、**Tab** で次の機体。この二つのキーだけでどの任務も最後まで進められる。もっとうまくやりたくなったら、キーボード、マウス、ゲームパッドで自分で操縦する。日本語と英語に対応。

**V** で外からの眺めと機体のカメラを切り替え、**Y** で、操縦は続けたまま別の機体のカメラを見る。そこで **Z** を押すと、そのカメラが操縦中の機体を追い続け、
ロボットからは見えないものを、ドローンが上から見せてくれる。タイトル画面の*リアルモード*では、[実際の遠隔操縦と同じく](docs/realism.md#realistic-mode)、
見えるのはカメラの映像だけ（実技試験では地上の操縦者の目線も）で、映像も実物と同じだけ遅れて届く。このモードの **V** は、機体から機体へ、実技試験ではカメラと地上を行き来する。

| | |
|---|---|
| **水無瀬** | 小さな町を襲う地震、水害、倉庫火災 |
| **訓練場** | はじめての救助、瓦礫の走行、操船、一等・二等無人航空機操縦士の実技 |
| **福島ロボットテストフィールド** | 空・陸・水の三台を一人で動かす総合訓練（公開資料から作った非公式モデル） |

| | |
|---|---|
| **トビ** 6枚ローター | 広い範囲の捜索、6 kg まで運ぶ |
| **ツバメ** 4枚ローター | 小さく速い。実技試験もこの機体 |
| **モグラ** 履帯とフリッパー | つぶれた屋根の下へ入り、音を聴き、ホースを引いて火に向かう |
| **カワウソ** ウォータージェット2基 | 屋根の上や流れの中から4人まで乗せる |

## 学ぶ

始動前の点検、本物と同じだけしかもたない電池、壁の陰で弱まる電波、屋内で失われる衛星測位。救助隊は、先に安全を確かめた道しか歩けない。
手順は出てきたところで教官が説明し、**手本を見る**で通しの実演を見られる。終わると、何が命と時間と点を失わせたかを振り返る。

## 開発に使う

プログラムも、プレイヤーと同じものを見て、同じ指示を出す。

```python
from helpful_drones import Simulator

with Simulator() as sim, sim.open("minase/quake", seed=7) as mission:
    tobi = mission["tobi"]
    tobi.check()
    tobi.take_off(height=30)
    mission.wait(lambda: tobi.state.height > 29)
    tobi.reach(40, 60, 30)
```

同じ入口から、[強化学習](python/examples/learn.py)、無改造の [ArduPilot ファームウェア](docs/programs.md#ardupilot)、シミュレーションの町を飛ぶ
[実機の双子](docs/programs.md#a-real-vehicle-in-the-simulation)、プレイ中のゲームに加わるプログラムがつながる。画面なしで動くので、
手元でも、[Docker のあるどのサーバーでも](docs/programs.md#somewhere-else)よい。

    python3 tools/sites/real.py takayama 36.1408 137.2590 --ja 高山 --en Takayama

[地図の上のどんな場所](docs/sites.md)も、訓練の舞台になる。

## どこまで本物か

飛行時間、速度、水、煙、電波、家の倒壊は、台本ではなく計算の結果で、理論値や公表値と比べて試験している。
[確かめたことと、省いたこと](docs/realism.md)。正式な訓練装置ではない。

## 手を入れる

`make check` がすべての検査を手元で、`ON=ホスト名` を付ければ Docker のある別のコンピューターで行う。どこに何があり、何を守るかは [AGENTS.md](AGENTS.md)。

## ライセンス

Helpful Drones は MIT ライセンスのオープンソースです：[LICENSE](LICENSE)。

第三者の素材はそれぞれのライセンスのままです：Microsoft Rocketbox の人物（MIT）、Poly Haven の空・地面・植物（CC0）、
B612 と BIZ UDPGothic のフォント（SIL OFL 1.1）、声とそのモデル、Rust のライブラリ。ゲーム内の Credits 画面と各ファイルの
隣の表示に名前と条件があります。OpenStreetMap や測量データから作った場所は、`sites/*/site.json` に帰属とライセンスを保ちます。

Created in [T3 Code](https://t3.codes).
