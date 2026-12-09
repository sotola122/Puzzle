## OTA更新

OTAは、ゲートウェイが開始を要求し、ノードがチャンクを順に受け取って予備スロットへ書き込む。全チャンクの受信後に検証し、成功した場合だけ再起動して新しいイメージへ切り替える。

```mermaid
sequenceDiagram
    participant G as ゲートウェイ
    participant N as ノード
    G->>N: 開始要求（イメージの大きさ）
    N-->>G: 受付
    loop 全チャンク
        G->>N: チャンク（seq, data, crc16）
        N-->>G: 進捗（ack_interval ごと）
    end
    N->>N: イメージを検証
    N-->>G: 完了
    N->>N: 再起動して切り替え
```

### チャンクの形式

チャンクは次の構造体で表す。`len`が244より小さいチャンクは、最後の1個だけに許す。

```c
typedef struct {
    uint16_t seq;        // チャンク番号（0起点）
    uint16_t len;        // 有効なデータ長
    uint8_t  data[244];  // ペイロード
    uint16_t crc16;      // seqからdataまでのCRC
} ota_chunk_t;

int ota_write_chunk(const ota_chunk_t *chunk)
{
    if (chunk->seq != expected_seq) {
        return OTA_ERR_SEQUENCE;
    }
    return flash_write(slot_offset(chunk->seq), chunk->data, chunk->len);
}
```

ノードは受信のたびに次の順で検査する。

1. `seq`が期待する番号と一致すること。
2. `crc16`が計算値と一致すること。
3. 書き込み先が予備スロットの範囲に収まること。

> [!TIP]
> ゲートウェイは8チャンクごとに進捗を問い合わせると、再送の範囲を小さくできる。問い合わせの間隔はノードの設定値`ota.ack_interval`で変えられる。

### 状態遷移

OTA中のノードは、待機、受信、検証の順に状態を移す。検証に失敗した場合、ノードは予備スロットを消去して待機へ戻る。
