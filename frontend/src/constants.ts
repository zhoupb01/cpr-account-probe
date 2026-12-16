export const DEFAULT_PROMPT = `不使用任何外部工具回答以下问题：

在一个黑色的袋子里放有三种口味的糖果，每种糖果有两种不同的形状（圆形和五角星形，不同的形状靠手感可以分辨）。现已知不同口味的糖和不同形状的数量统计如下表。参赛者需要在活动前决定摸出的糖果数目，那么，最少取出多少个糖果才能保证手中同时拥有不同形状的苹果味和桃子味的糖？（同时手中有圆形苹果味匹配五角星桃子味糖果，或者有圆形桃子味匹配五角星苹果味糖果都满足要求）

        苹果味  桃子味  西瓜味
圆形       7      9      8
五角星形   7      6      4`

export const MAX_REPEAT = 10

// 宿主管理桥同时最多 8 个在途请求，留出余量给读取列表等请求
export const MAX_CONCURRENCY = 6
export const DEFAULT_CONCURRENCY = 3

export const REFRESH_MS = 30_000

export const CACHE_PERIODS = [
  { label: '24 小时', value: '1' },
  { label: '7 天', value: '7' },
]
// 请求太少时命中率没有意义，不显示
export const MIN_CACHE_REQUESTS = 20
// 低于这个数标红，并排到前面
export const LOW_CACHE_HIT_RATE = 0.9

// 模型不支持的档位由上游报错
export const REASONING_EFFORTS = ['low', 'high', 'xhigh', 'max']
export const DEFAULT_REASONING_EFFORT = 'high'

// 名字含这些字样的 Key 排在前面，默认选中第一个可用的
export const PREFERRED_KEY_PATTERN = /测试|test/i
