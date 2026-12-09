## 2. 通信方式 {#protocol}

### 2.1. 用語 {#terms}

| 用語 | 意味 |
| --- | --- |
| ノード | 観測値を送信する装置 |
| ゲートウェイ | 観測値を集約する装置 |

<!-- pdf-table: compact, keep-together -->
| 項目 | 値 | 単位 |
| --- | --- | --- |
| 周期 | 10 | 秒 |
| 最大長 | 64 | バイト |

### 2.2. 通知フレーム

![通知フレームの構造](../../assets/generated/frame.svg)

```mermaid
sequenceDiagram
  Node->>Gateway: notify
```

```bash
./notify --period 10 --verbose
```

<span style="text-decoration: overline;">RESET</span> は、論理が反転した信号を表す。
温度は 25<sup>℃</sup> 付近で校正する。

<table>
<tr><th>区分</th><th>内容</th></tr>
<tr><td rowspan="2"><b>制御</b></td><td>開始</td></tr>
<tr><td>停止</td></tr>
</table>
