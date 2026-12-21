//! Text hygiene over every string of a Puzzle-format file: radical characters
//! (`E_MODEL_RADICAL`) and `TODO(` markers (`E_MODEL_TODO`). `OpenAPI` and
//! `AsyncAPI` files are not checked.

use std::path::Path;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::yaml::{Positions, child};

/// The ideograph that replaces each radical character that has one, as
/// (radical, ideograph), sorted by radical: the NFKC form of the radical,
/// except U+2ED1, which NFKC leaves unchanged and maps to U+9577 here.
/// Radicals not listed have no replacement and are still errors.
pub(crate) static RADICAL_FALLBACKS: &[(char, char)] = &[
    ('\u{2E9F}', '\u{6BCD}'), // U+2E9F ⺟ -> U+6BCD 母
    ('\u{2ED1}', '\u{9577}'), // U+2ED1 ⻑ -> U+9577 長
    ('\u{2EF3}', '\u{9F9F}'), // U+2EF3 ⻳ -> U+9F9F 龟
    ('\u{2F00}', '\u{4E00}'), // U+2F00 ⼀ -> U+4E00 一
    ('\u{2F01}', '\u{4E28}'), // U+2F01 ⼁ -> U+4E28 丨
    ('\u{2F02}', '\u{4E36}'), // U+2F02 ⼂ -> U+4E36 丶
    ('\u{2F03}', '\u{4E3F}'), // U+2F03 ⼃ -> U+4E3F 丿
    ('\u{2F04}', '\u{4E59}'), // U+2F04 ⼄ -> U+4E59 乙
    ('\u{2F05}', '\u{4E85}'), // U+2F05 ⼅ -> U+4E85 亅
    ('\u{2F06}', '\u{4E8C}'), // U+2F06 ⼆ -> U+4E8C 二
    ('\u{2F07}', '\u{4EA0}'), // U+2F07 ⼇ -> U+4EA0 亠
    ('\u{2F08}', '\u{4EBA}'), // U+2F08 ⼈ -> U+4EBA 人
    ('\u{2F09}', '\u{513F}'), // U+2F09 ⼉ -> U+513F 儿
    ('\u{2F0A}', '\u{5165}'), // U+2F0A ⼊ -> U+5165 入
    ('\u{2F0B}', '\u{516B}'), // U+2F0B ⼋ -> U+516B 八
    ('\u{2F0C}', '\u{5182}'), // U+2F0C ⼌ -> U+5182 冂
    ('\u{2F0D}', '\u{5196}'), // U+2F0D ⼍ -> U+5196 冖
    ('\u{2F0E}', '\u{51AB}'), // U+2F0E ⼎ -> U+51AB 冫
    ('\u{2F0F}', '\u{51E0}'), // U+2F0F ⼏ -> U+51E0 几
    ('\u{2F10}', '\u{51F5}'), // U+2F10 ⼐ -> U+51F5 凵
    ('\u{2F11}', '\u{5200}'), // U+2F11 ⼑ -> U+5200 刀
    ('\u{2F12}', '\u{529B}'), // U+2F12 ⼒ -> U+529B 力
    ('\u{2F13}', '\u{52F9}'), // U+2F13 ⼓ -> U+52F9 勹
    ('\u{2F14}', '\u{5315}'), // U+2F14 ⼔ -> U+5315 匕
    ('\u{2F15}', '\u{531A}'), // U+2F15 ⼕ -> U+531A 匚
    ('\u{2F16}', '\u{5338}'), // U+2F16 ⼖ -> U+5338 匸
    ('\u{2F17}', '\u{5341}'), // U+2F17 ⼗ -> U+5341 十
    ('\u{2F18}', '\u{535C}'), // U+2F18 ⼘ -> U+535C 卜
    ('\u{2F19}', '\u{5369}'), // U+2F19 ⼙ -> U+5369 卩
    ('\u{2F1A}', '\u{5382}'), // U+2F1A ⼚ -> U+5382 厂
    ('\u{2F1B}', '\u{53B6}'), // U+2F1B ⼛ -> U+53B6 厶
    ('\u{2F1C}', '\u{53C8}'), // U+2F1C ⼜ -> U+53C8 又
    ('\u{2F1D}', '\u{53E3}'), // U+2F1D ⼝ -> U+53E3 口
    ('\u{2F1E}', '\u{56D7}'), // U+2F1E ⼞ -> U+56D7 囗
    ('\u{2F1F}', '\u{571F}'), // U+2F1F ⼟ -> U+571F 土
    ('\u{2F20}', '\u{58EB}'), // U+2F20 ⼠ -> U+58EB 士
    ('\u{2F21}', '\u{5902}'), // U+2F21 ⼡ -> U+5902 夂
    ('\u{2F22}', '\u{590A}'), // U+2F22 ⼢ -> U+590A 夊
    ('\u{2F23}', '\u{5915}'), // U+2F23 ⼣ -> U+5915 夕
    ('\u{2F24}', '\u{5927}'), // U+2F24 ⼤ -> U+5927 大
    ('\u{2F25}', '\u{5973}'), // U+2F25 ⼥ -> U+5973 女
    ('\u{2F26}', '\u{5B50}'), // U+2F26 ⼦ -> U+5B50 子
    ('\u{2F27}', '\u{5B80}'), // U+2F27 ⼧ -> U+5B80 宀
    ('\u{2F28}', '\u{5BF8}'), // U+2F28 ⼨ -> U+5BF8 寸
    ('\u{2F29}', '\u{5C0F}'), // U+2F29 ⼩ -> U+5C0F 小
    ('\u{2F2A}', '\u{5C22}'), // U+2F2A ⼪ -> U+5C22 尢
    ('\u{2F2B}', '\u{5C38}'), // U+2F2B ⼫ -> U+5C38 尸
    ('\u{2F2C}', '\u{5C6E}'), // U+2F2C ⼬ -> U+5C6E 屮
    ('\u{2F2D}', '\u{5C71}'), // U+2F2D ⼭ -> U+5C71 山
    ('\u{2F2E}', '\u{5DDB}'), // U+2F2E ⼮ -> U+5DDB 巛
    ('\u{2F2F}', '\u{5DE5}'), // U+2F2F ⼯ -> U+5DE5 工
    ('\u{2F30}', '\u{5DF1}'), // U+2F30 ⼰ -> U+5DF1 己
    ('\u{2F31}', '\u{5DFE}'), // U+2F31 ⼱ -> U+5DFE 巾
    ('\u{2F32}', '\u{5E72}'), // U+2F32 ⼲ -> U+5E72 干
    ('\u{2F33}', '\u{5E7A}'), // U+2F33 ⼳ -> U+5E7A 幺
    ('\u{2F34}', '\u{5E7F}'), // U+2F34 ⼴ -> U+5E7F 广
    ('\u{2F35}', '\u{5EF4}'), // U+2F35 ⼵ -> U+5EF4 廴
    ('\u{2F36}', '\u{5EFE}'), // U+2F36 ⼶ -> U+5EFE 廾
    ('\u{2F37}', '\u{5F0B}'), // U+2F37 ⼷ -> U+5F0B 弋
    ('\u{2F38}', '\u{5F13}'), // U+2F38 ⼸ -> U+5F13 弓
    ('\u{2F39}', '\u{5F50}'), // U+2F39 ⼹ -> U+5F50 彐
    ('\u{2F3A}', '\u{5F61}'), // U+2F3A ⼺ -> U+5F61 彡
    ('\u{2F3B}', '\u{5F73}'), // U+2F3B ⼻ -> U+5F73 彳
    ('\u{2F3C}', '\u{5FC3}'), // U+2F3C ⼼ -> U+5FC3 心
    ('\u{2F3D}', '\u{6208}'), // U+2F3D ⼽ -> U+6208 戈
    ('\u{2F3E}', '\u{6236}'), // U+2F3E ⼾ -> U+6236 戶
    ('\u{2F3F}', '\u{624B}'), // U+2F3F ⼿ -> U+624B 手
    ('\u{2F40}', '\u{652F}'), // U+2F40 ⽀ -> U+652F 支
    ('\u{2F41}', '\u{6534}'), // U+2F41 ⽁ -> U+6534 攴
    ('\u{2F42}', '\u{6587}'), // U+2F42 ⽂ -> U+6587 文
    ('\u{2F43}', '\u{6597}'), // U+2F43 ⽃ -> U+6597 斗
    ('\u{2F44}', '\u{65A4}'), // U+2F44 ⽄ -> U+65A4 斤
    ('\u{2F45}', '\u{65B9}'), // U+2F45 ⽅ -> U+65B9 方
    ('\u{2F46}', '\u{65E0}'), // U+2F46 ⽆ -> U+65E0 无
    ('\u{2F47}', '\u{65E5}'), // U+2F47 ⽇ -> U+65E5 日
    ('\u{2F48}', '\u{66F0}'), // U+2F48 ⽈ -> U+66F0 曰
    ('\u{2F49}', '\u{6708}'), // U+2F49 ⽉ -> U+6708 月
    ('\u{2F4A}', '\u{6728}'), // U+2F4A ⽊ -> U+6728 木
    ('\u{2F4B}', '\u{6B20}'), // U+2F4B ⽋ -> U+6B20 欠
    ('\u{2F4C}', '\u{6B62}'), // U+2F4C ⽌ -> U+6B62 止
    ('\u{2F4D}', '\u{6B79}'), // U+2F4D ⽍ -> U+6B79 歹
    ('\u{2F4E}', '\u{6BB3}'), // U+2F4E ⽎ -> U+6BB3 殳
    ('\u{2F4F}', '\u{6BCB}'), // U+2F4F ⽏ -> U+6BCB 毋
    ('\u{2F50}', '\u{6BD4}'), // U+2F50 ⽐ -> U+6BD4 比
    ('\u{2F51}', '\u{6BDB}'), // U+2F51 ⽑ -> U+6BDB 毛
    ('\u{2F52}', '\u{6C0F}'), // U+2F52 ⽒ -> U+6C0F 氏
    ('\u{2F53}', '\u{6C14}'), // U+2F53 ⽓ -> U+6C14 气
    ('\u{2F54}', '\u{6C34}'), // U+2F54 ⽔ -> U+6C34 水
    ('\u{2F55}', '\u{706B}'), // U+2F55 ⽕ -> U+706B 火
    ('\u{2F56}', '\u{722A}'), // U+2F56 ⽖ -> U+722A 爪
    ('\u{2F57}', '\u{7236}'), // U+2F57 ⽗ -> U+7236 父
    ('\u{2F58}', '\u{723B}'), // U+2F58 ⽘ -> U+723B 爻
    ('\u{2F59}', '\u{723F}'), // U+2F59 ⽙ -> U+723F 爿
    ('\u{2F5A}', '\u{7247}'), // U+2F5A ⽚ -> U+7247 片
    ('\u{2F5B}', '\u{7259}'), // U+2F5B ⽛ -> U+7259 牙
    ('\u{2F5C}', '\u{725B}'), // U+2F5C ⽜ -> U+725B 牛
    ('\u{2F5D}', '\u{72AC}'), // U+2F5D ⽝ -> U+72AC 犬
    ('\u{2F5E}', '\u{7384}'), // U+2F5E ⽞ -> U+7384 玄
    ('\u{2F5F}', '\u{7389}'), // U+2F5F ⽟ -> U+7389 玉
    ('\u{2F60}', '\u{74DC}'), // U+2F60 ⽠ -> U+74DC 瓜
    ('\u{2F61}', '\u{74E6}'), // U+2F61 ⽡ -> U+74E6 瓦
    ('\u{2F62}', '\u{7518}'), // U+2F62 ⽢ -> U+7518 甘
    ('\u{2F63}', '\u{751F}'), // U+2F63 ⽣ -> U+751F 生
    ('\u{2F64}', '\u{7528}'), // U+2F64 ⽤ -> U+7528 用
    ('\u{2F65}', '\u{7530}'), // U+2F65 ⽥ -> U+7530 田
    ('\u{2F66}', '\u{758B}'), // U+2F66 ⽦ -> U+758B 疋
    ('\u{2F67}', '\u{7592}'), // U+2F67 ⽧ -> U+7592 疒
    ('\u{2F68}', '\u{7676}'), // U+2F68 ⽨ -> U+7676 癶
    ('\u{2F69}', '\u{767D}'), // U+2F69 ⽩ -> U+767D 白
    ('\u{2F6A}', '\u{76AE}'), // U+2F6A ⽪ -> U+76AE 皮
    ('\u{2F6B}', '\u{76BF}'), // U+2F6B ⽫ -> U+76BF 皿
    ('\u{2F6C}', '\u{76EE}'), // U+2F6C ⽬ -> U+76EE 目
    ('\u{2F6D}', '\u{77DB}'), // U+2F6D ⽭ -> U+77DB 矛
    ('\u{2F6E}', '\u{77E2}'), // U+2F6E ⽮ -> U+77E2 矢
    ('\u{2F6F}', '\u{77F3}'), // U+2F6F ⽯ -> U+77F3 石
    ('\u{2F70}', '\u{793A}'), // U+2F70 ⽰ -> U+793A 示
    ('\u{2F71}', '\u{79B8}'), // U+2F71 ⽱ -> U+79B8 禸
    ('\u{2F72}', '\u{79BE}'), // U+2F72 ⽲ -> U+79BE 禾
    ('\u{2F73}', '\u{7A74}'), // U+2F73 ⽳ -> U+7A74 穴
    ('\u{2F74}', '\u{7ACB}'), // U+2F74 ⽴ -> U+7ACB 立
    ('\u{2F75}', '\u{7AF9}'), // U+2F75 ⽵ -> U+7AF9 竹
    ('\u{2F76}', '\u{7C73}'), // U+2F76 ⽶ -> U+7C73 米
    ('\u{2F77}', '\u{7CF8}'), // U+2F77 ⽷ -> U+7CF8 糸
    ('\u{2F78}', '\u{7F36}'), // U+2F78 ⽸ -> U+7F36 缶
    ('\u{2F79}', '\u{7F51}'), // U+2F79 ⽹ -> U+7F51 网
    ('\u{2F7A}', '\u{7F8A}'), // U+2F7A ⽺ -> U+7F8A 羊
    ('\u{2F7B}', '\u{7FBD}'), // U+2F7B ⽻ -> U+7FBD 羽
    ('\u{2F7C}', '\u{8001}'), // U+2F7C ⽼ -> U+8001 老
    ('\u{2F7D}', '\u{800C}'), // U+2F7D ⽽ -> U+800C 而
    ('\u{2F7E}', '\u{8012}'), // U+2F7E ⽾ -> U+8012 耒
    ('\u{2F7F}', '\u{8033}'), // U+2F7F ⽿ -> U+8033 耳
    ('\u{2F80}', '\u{807F}'), // U+2F80 ⾀ -> U+807F 聿
    ('\u{2F81}', '\u{8089}'), // U+2F81 ⾁ -> U+8089 肉
    ('\u{2F82}', '\u{81E3}'), // U+2F82 ⾂ -> U+81E3 臣
    ('\u{2F83}', '\u{81EA}'), // U+2F83 ⾃ -> U+81EA 自
    ('\u{2F84}', '\u{81F3}'), // U+2F84 ⾄ -> U+81F3 至
    ('\u{2F85}', '\u{81FC}'), // U+2F85 ⾅ -> U+81FC 臼
    ('\u{2F86}', '\u{820C}'), // U+2F86 ⾆ -> U+820C 舌
    ('\u{2F87}', '\u{821B}'), // U+2F87 ⾇ -> U+821B 舛
    ('\u{2F88}', '\u{821F}'), // U+2F88 ⾈ -> U+821F 舟
    ('\u{2F89}', '\u{826E}'), // U+2F89 ⾉ -> U+826E 艮
    ('\u{2F8A}', '\u{8272}'), // U+2F8A ⾊ -> U+8272 色
    ('\u{2F8B}', '\u{8278}'), // U+2F8B ⾋ -> U+8278 艸
    ('\u{2F8C}', '\u{864D}'), // U+2F8C ⾌ -> U+864D 虍
    ('\u{2F8D}', '\u{866B}'), // U+2F8D ⾍ -> U+866B 虫
    ('\u{2F8E}', '\u{8840}'), // U+2F8E ⾎ -> U+8840 血
    ('\u{2F8F}', '\u{884C}'), // U+2F8F ⾏ -> U+884C 行
    ('\u{2F90}', '\u{8863}'), // U+2F90 ⾐ -> U+8863 衣
    ('\u{2F91}', '\u{897E}'), // U+2F91 ⾑ -> U+897E 襾
    ('\u{2F92}', '\u{898B}'), // U+2F92 ⾒ -> U+898B 見
    ('\u{2F93}', '\u{89D2}'), // U+2F93 ⾓ -> U+89D2 角
    ('\u{2F94}', '\u{8A00}'), // U+2F94 ⾔ -> U+8A00 言
    ('\u{2F95}', '\u{8C37}'), // U+2F95 ⾕ -> U+8C37 谷
    ('\u{2F96}', '\u{8C46}'), // U+2F96 ⾖ -> U+8C46 豆
    ('\u{2F97}', '\u{8C55}'), // U+2F97 ⾗ -> U+8C55 豕
    ('\u{2F98}', '\u{8C78}'), // U+2F98 ⾘ -> U+8C78 豸
    ('\u{2F99}', '\u{8C9D}'), // U+2F99 ⾙ -> U+8C9D 貝
    ('\u{2F9A}', '\u{8D64}'), // U+2F9A ⾚ -> U+8D64 赤
    ('\u{2F9B}', '\u{8D70}'), // U+2F9B ⾛ -> U+8D70 走
    ('\u{2F9C}', '\u{8DB3}'), // U+2F9C ⾜ -> U+8DB3 足
    ('\u{2F9D}', '\u{8EAB}'), // U+2F9D ⾝ -> U+8EAB 身
    ('\u{2F9E}', '\u{8ECA}'), // U+2F9E ⾞ -> U+8ECA 車
    ('\u{2F9F}', '\u{8F9B}'), // U+2F9F ⾟ -> U+8F9B 辛
    ('\u{2FA0}', '\u{8FB0}'), // U+2FA0 ⾠ -> U+8FB0 辰
    ('\u{2FA1}', '\u{8FB5}'), // U+2FA1 ⾡ -> U+8FB5 辵
    ('\u{2FA2}', '\u{9091}'), // U+2FA2 ⾢ -> U+9091 邑
    ('\u{2FA3}', '\u{9149}'), // U+2FA3 ⾣ -> U+9149 酉
    ('\u{2FA4}', '\u{91C6}'), // U+2FA4 ⾤ -> U+91C6 釆
    ('\u{2FA5}', '\u{91CC}'), // U+2FA5 ⾥ -> U+91CC 里
    ('\u{2FA6}', '\u{91D1}'), // U+2FA6 ⾦ -> U+91D1 金
    ('\u{2FA7}', '\u{9577}'), // U+2FA7 ⾧ -> U+9577 長
    ('\u{2FA8}', '\u{9580}'), // U+2FA8 ⾨ -> U+9580 門
    ('\u{2FA9}', '\u{961C}'), // U+2FA9 ⾩ -> U+961C 阜
    ('\u{2FAA}', '\u{96B6}'), // U+2FAA ⾪ -> U+96B6 隶
    ('\u{2FAB}', '\u{96B9}'), // U+2FAB ⾫ -> U+96B9 隹
    ('\u{2FAC}', '\u{96E8}'), // U+2FAC ⾬ -> U+96E8 雨
    ('\u{2FAD}', '\u{9751}'), // U+2FAD ⾭ -> U+9751 靑
    ('\u{2FAE}', '\u{975E}'), // U+2FAE ⾮ -> U+975E 非
    ('\u{2FAF}', '\u{9762}'), // U+2FAF ⾯ -> U+9762 面
    ('\u{2FB0}', '\u{9769}'), // U+2FB0 ⾰ -> U+9769 革
    ('\u{2FB1}', '\u{97CB}'), // U+2FB1 ⾱ -> U+97CB 韋
    ('\u{2FB2}', '\u{97ED}'), // U+2FB2 ⾲ -> U+97ED 韭
    ('\u{2FB3}', '\u{97F3}'), // U+2FB3 ⾳ -> U+97F3 音
    ('\u{2FB4}', '\u{9801}'), // U+2FB4 ⾴ -> U+9801 頁
    ('\u{2FB5}', '\u{98A8}'), // U+2FB5 ⾵ -> U+98A8 風
    ('\u{2FB6}', '\u{98DB}'), // U+2FB6 ⾶ -> U+98DB 飛
    ('\u{2FB7}', '\u{98DF}'), // U+2FB7 ⾷ -> U+98DF 食
    ('\u{2FB8}', '\u{9996}'), // U+2FB8 ⾸ -> U+9996 首
    ('\u{2FB9}', '\u{9999}'), // U+2FB9 ⾹ -> U+9999 香
    ('\u{2FBA}', '\u{99AC}'), // U+2FBA ⾺ -> U+99AC 馬
    ('\u{2FBB}', '\u{9AA8}'), // U+2FBB ⾻ -> U+9AA8 骨
    ('\u{2FBC}', '\u{9AD8}'), // U+2FBC ⾼ -> U+9AD8 高
    ('\u{2FBD}', '\u{9ADF}'), // U+2FBD ⾽ -> U+9ADF 髟
    ('\u{2FBE}', '\u{9B25}'), // U+2FBE ⾾ -> U+9B25 鬥
    ('\u{2FBF}', '\u{9B2F}'), // U+2FBF ⾿ -> U+9B2F 鬯
    ('\u{2FC0}', '\u{9B32}'), // U+2FC0 ⿀ -> U+9B32 鬲
    ('\u{2FC1}', '\u{9B3C}'), // U+2FC1 ⿁ -> U+9B3C 鬼
    ('\u{2FC2}', '\u{9B5A}'), // U+2FC2 ⿂ -> U+9B5A 魚
    ('\u{2FC3}', '\u{9CE5}'), // U+2FC3 ⿃ -> U+9CE5 鳥
    ('\u{2FC4}', '\u{9E75}'), // U+2FC4 ⿄ -> U+9E75 鹵
    ('\u{2FC5}', '\u{9E7F}'), // U+2FC5 ⿅ -> U+9E7F 鹿
    ('\u{2FC6}', '\u{9EA5}'), // U+2FC6 ⿆ -> U+9EA5 麥
    ('\u{2FC7}', '\u{9EBB}'), // U+2FC7 ⿇ -> U+9EBB 麻
    ('\u{2FC8}', '\u{9EC3}'), // U+2FC8 ⿈ -> U+9EC3 黃
    ('\u{2FC9}', '\u{9ECD}'), // U+2FC9 ⿉ -> U+9ECD 黍
    ('\u{2FCA}', '\u{9ED1}'), // U+2FCA ⿊ -> U+9ED1 黑
    ('\u{2FCB}', '\u{9EF9}'), // U+2FCB ⿋ -> U+9EF9 黹
    ('\u{2FCC}', '\u{9EFD}'), // U+2FCC ⿌ -> U+9EFD 黽
    ('\u{2FCD}', '\u{9F0E}'), // U+2FCD ⿍ -> U+9F0E 鼎
    ('\u{2FCE}', '\u{9F13}'), // U+2FCE ⿎ -> U+9F13 鼓
    ('\u{2FCF}', '\u{9F20}'), // U+2FCF ⿏ -> U+9F20 鼠
    ('\u{2FD0}', '\u{9F3B}'), // U+2FD0 ⿐ -> U+9F3B 鼻
    ('\u{2FD1}', '\u{9F4A}'), // U+2FD1 ⿑ -> U+9F4A 齊
    ('\u{2FD2}', '\u{9F52}'), // U+2FD2 ⿒ -> U+9F52 齒
    ('\u{2FD3}', '\u{9F8D}'), // U+2FD3 ⿓ -> U+9F8D 龍
    ('\u{2FD4}', '\u{9F9C}'), // U+2FD4 ⿔ -> U+9F9C 龜
    ('\u{2FD5}', '\u{9FA0}'), // U+2FD5 ⿕ -> U+9FA0 龠
];

/// A character of the CJK Radicals Supplement (U+2E80–U+2EFF) or Kangxi
/// Radicals (U+2F00–U+2FDF) blocks.
pub(crate) fn is_radical(c: char) -> bool {
    matches!(c, '\u{2E80}'..='\u{2EFF}' | '\u{2F00}'..='\u{2FDF}')
}

/// The ideograph to write instead of a radical, if [`RADICAL_FALLBACKS`]
/// has one.
pub(crate) fn replacement(c: char) -> Option<char> {
    RADICAL_FALLBACKS
        .binary_search_by_key(&c, |&(radical, _)| radical)
        .ok()
        .map(|index| RADICAL_FALLBACKS[index].1)
}

/// NFKC with surrounding white space removed: the form text is compared in.
pub(crate) fn normalize(text: &str) -> String {
    let normalized: String = text.nfkc().collect();
    let trimmed = normalized.trim();
    if trimmed.len() == normalized.len() {
        normalized
    } else {
        trimmed.to_owned()
    }
}

/// Checks every string of `value` (keys are not checked).
pub(crate) fn check(value: &Value, positions: &Positions, file: &Path, out: &mut Diagnostics) {
    let mut pointer = String::new();
    walk(value, &mut pointer, positions, file, out);
}

fn walk(
    value: &Value,
    pointer: &mut String,
    positions: &Positions,
    file: &Path,
    out: &mut Diagnostics,
) {
    match value {
        Value::String(text) => check_string(text, pointer, positions, file, out),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                let mark = pointer.len();
                pointer.push('/');
                pointer.push_str(&index.to_string());
                walk(item, pointer, positions, file, out);
                pointer.truncate(mark);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                let mark = pointer.len();
                let next = child(pointer, key);
                pointer.clear();
                pointer.push_str(&next);
                walk(item, pointer, positions, file, out);
                pointer.truncate(mark);
            }
        }
        _ => {}
    }
}

fn check_string(
    text: &str,
    pointer: &str,
    positions: &Positions,
    file: &Path,
    out: &mut Diagnostics,
) {
    let span = || {
        let pos = positions.nearest(pointer);
        Span {
            file: file.to_path_buf(),
            line: pos.line,
            column: pos.column,
        }
    };
    // One diagnostic per string, naming its distinct radicals in order.
    let mut seen: Vec<char> = Vec::new();
    for c in text.chars().filter(|&c| is_radical(c)) {
        if !seen.contains(&c) {
            seen.push(c);
        }
    }
    if !seen.is_empty() {
        let named: Vec<String> = seen
            .iter()
            .map(|&c| format!("'{c}' (U+{:04X})", u32::from(c)))
            .collect();
        let message = if named.len() == 1 {
            format!("radical character {} in text", named[0])
        } else {
            format!("radical characters {} in text", named.join(", "))
        };
        let replacements: Vec<String> = seen
            .iter()
            .filter_map(|&c| {
                replacement(c).map(|ideograph| {
                    format!(
                        "write '{ideograph}' (U+{:04X}) for '{c}'",
                        u32::from(ideograph)
                    )
                })
            })
            .collect();
        let mut diagnostic = Diagnostic::new(codes::E_MODEL_RADICAL, message).with_span(span());
        if !replacements.is_empty() {
            diagnostic = diagnostic.with_hint(replacements.join("; "));
        }
        out.push(diagnostic);
    }
    if text.contains("TODO(") {
        out.push(
            Diagnostic::new(codes::E_MODEL_TODO, "unresolved `TODO(` marker in text")
                .with_span(span()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::parse;

    fn run(text: &str) -> Diagnostics {
        let parsed = parse(text).unwrap();
        let mut out = Diagnostics::new();
        check(
            &parsed.value,
            &parsed.positions,
            Path::new("model/a.yaml"),
            &mut out,
        );
        out
    }

    #[test]
    fn kangxi_radical_is_reported_with_its_nfkc_replacement() {
        let found = run("a: ok\nb: \"\u{2F00}x\"\n");
        let diagnostic = found.iter().next().unwrap();
        assert_eq!(diagnostic.code, codes::E_MODEL_RADICAL);
        assert_eq!(diagnostic.span.as_ref().unwrap().line, 2);
        assert_eq!(
            diagnostic.hint.as_deref(),
            Some("write '\u{4E00}' (U+4E00) for '\u{2F00}'")
        );
    }

    #[test]
    fn one_diagnostic_per_string_lists_every_radical_once() {
        let found = run("a: \"\u{2E80}\u{2ED1}\u{2E80}\"\n");
        let diagnostics: Vec<_> = found.iter().collect();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].message,
            "radical characters '\u{2E80}' (U+2E80), '\u{2ED1}' (U+2ED1) in text"
        );
        // U+2E80 has no replacement; U+2ED1 has the fallback NFKC lacks.
        assert_eq!(
            diagnostics[0].hint.as_deref(),
            Some("write '\u{9577}' (U+9577) for '\u{2ED1}'")
        );
    }

    #[test]
    fn the_table_is_sorted_and_every_entry_but_one_is_the_nfkc_form() {
        assert_eq!(RADICAL_FALLBACKS.len(), 217);
        assert!(RADICAL_FALLBACKS.windows(2).all(|w| w[0].0 < w[1].0));
        for &(from, to) in RADICAL_FALLBACKS {
            assert!(is_radical(from));
            let nfkc: String = from.to_string().nfkc().collect();
            if from == '\u{2ED1}' {
                assert_eq!(nfkc, from.to_string());
                assert_eq!(to, '\u{9577}');
            } else {
                assert_eq!(nfkc, to.to_string(), "U+{:04X}", u32::from(from));
            }
        }
    }

    #[test]
    fn todo_marker_is_reported_on_its_line() {
        let found = run("list:\n  - fine\n  - \"TODO(owner) fill in\"\n");
        let codes_found: Vec<_> = found
            .iter()
            .map(|d| (d.code, d.span.as_ref().unwrap().line))
            .collect();
        assert_eq!(codes_found, [(codes::E_MODEL_TODO, 3)]);
    }

    #[test]
    fn plain_text_passes() {
        assert!(run("a: Sensor Gateway\nb: [1, 2]\n").is_empty());
    }
}
