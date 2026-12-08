# 模板参考

Saien 只读取本地模板。仓库中的 [模块模板](../examples/templates/ta-module/template.toml) 和 [功能模板](../examples/templates/ta-feature/template.toml) 演示 Ta 404 的目录约定，不将 Ta 规则写入生成器。

## Ta 模板的使用范围

示例依据“项目、模块和功能”笔记中的目录与接口约定重新编写，不包含业务实现、服务地址、凭据或框架源码。输出需要目标 Ta 项目提供 Vue 2、Vue Router、`@common/js/public-ant-modules` 和 `@common/components/routesContainer.vue`；这些文件不是独立运行的前端项目。

HTML 入口固定引用 `/src/project/<module_name>/<module_name>.js`。实际接入时，`--output` 应指向目标 Ta 项目的 `src/project`；下文使用 `sandbox/src/project`，方便先检查生成结果。项目采用不同业务根目录时，先修改自己持有的 HTML 模板。

## 变量

| 模板 | 变量 | 必填或默认值 | 用途 |
| --- | --- | --- | --- |
| 模块 | `module_name` | 必填 | 模块目录、同名 HTML/JS 和路由名称前缀 |
| 模块 | `module_title` | `业务模块` | HTML 标题 |
| 模块 | `feature_name` | `overview` | 初始功能目录、Vue 文件名和路由路径 |
| 模块 | `feature_title` | `概览` | 初始功能页面与路由标题 |
| 功能 | `module_name` | 必填 | 已有模块目录和路由名称前缀 |
| 功能 | `feature_name` | 必填 | 新增功能目录、Vue 文件名和路由路径 |
| 功能 | `feature_title` | `业务功能` | 新增功能页面与路由标题 |

名称推荐采用 `order`、`query` 等简单名称；也可生成中文名称，但需确认目标项目的打包和菜单规则。Saien 不转换大小写或命名风格，也不做 HTML/JavaScript 上下文转义。此示例的名称和标题应使用普通文字，不包含引号、反斜杠、换行或 HTML 标记；需要这些字符时，先调整模板的目标语言表达方式。路径变量不能包含目录分隔符。

## 预览和生成模块

在 Saien 仓库根目录执行；以下单行命令可用于 Bash、zsh 和 PowerShell，需已安装 Rust 工具链。

```sh
cargo run --locked -- generate ./examples/templates/ta-module --output ./sandbox/src/project --set module_name=order --set module_title=订单管理 --dry-run
```

预览只校验和列出计划，不创建 `sandbox` 或其他输出目录。确认结果后去掉 `--dry-run`；脚本中可显式选择失败策略：

```sh
cargo run --locked -- generate ./examples/templates/ta-module --output ./sandbox/src/project --set module_name=order --set module_title=订单管理 --on-error keep
```

默认生成以下六个文件，初始功能已经包含在新模块自己的路由聚合中：

```text
order/
├── order.html
├── order.js
├── router/
│   ├── index.js
│   └── routes.js
└── modulePart/
    └── overview/
        ├── overview.vue
        └── routes.js
```

可重复传入 `--set feature_name=list --set feature_title=订单列表` 自定义初始功能。变量有默认值时可以省略；显式值优先。没有默认值的变量缺失、输入未知变量或重复变量时，直接报错，不通过交互补填。

## 给已有模块添加功能

先确认已有 `order` 模块，再预览和生成；生成器不会判断它是否已完成 Ta 接入，也不会因为提供了模块名而修改已有配置。

```sh
cargo run --locked -- generate ./examples/templates/ta-feature --output ./sandbox/src/project --set module_name=order --set feature_name=query --set feature_title=订单查询 --dry-run
cargo run --locked -- generate ./examples/templates/ta-feature --output ./sandbox/src/project --set module_name=order --set feature_name=query --set feature_title=订单查询 --on-error keep
```

只新增 `order/modulePart/query/query.vue` 和 `order/modulePart/query/routes.js`。`order.html`、`order.js` 和 `router/routes.js` 等原文件保持不变。如果模块目录尚不存在，模板也会创建相应目录；这不等于创建了完整模块，应先使用模块模板。

## 生成后的手工接入

1. **聚合功能路由。** 初始功能随模块模板接入。新增 `query` 后，手工编辑已有 `order/router/routes.js`：导入 `queryRoutes`，并把 `...queryRoutes` 加入 `children`。

   ```js
   import queryRoutes from '../modulePart/query/routes.js'
   ```

   保留已有初始功能，聚合后示例为 `children: [...initialFeatureRoutes, ...queryRoutes]`。Saien 不合并或修改已有源码。

2. **注册构建入口。** 在目标项目的实际 Vite 配置中找到 `cli.modules`，按项目现有写法登记 `order` 对应的 HTML 入口。笔记总览使用 `viteCommonConfig.ts`，模块注入段使用 `viteCommandConfig.ts`，文件名存在差异，应以目标项目实际配置为准；不要因示例而新建或改名配置文件。

3. **配置菜单。** 在管理系统的“资源管理 → 功能资源管理”登记功能地址。默认初始页为 `order.html#/overview`，新增功能为 `order.html#/query`；地址应与功能路由的 `path` 一致。项目使用不同部署前缀时按实际情况调整。

4. **在目标项目验证。** 使用该项目已有的开发、构建和页面访问流程检查登录、公共组件与菜单。Saien 的验收验证生成文件和引用一致性，不替代 Ta 项目集成测试。

## 冲突、失败和退出码

- 只要一个最终文件已存在，整次生成在写入前拒绝，不覆盖、跳过或自动改名。重复执行相同命令也会冲突；已有真实目录可以复用，仅 ASCII 大小写不同的目录或文件不能作为别名复用。
- 每次调用都重新校验和构建计划。预览不是保存的计划，也不锁定目录；执行时仍检查目标并排他创建文件。
- 默认 `--on-error ask`：写入中途失败时，仅在 stdin 和 stderr 都可交互时询问，输入 `k`/`keep` 保留、`c`/`clean` 清理、`q`/`cancel` 取消并保留；EOF 或无法读取选择时也保留。无可用交互终端时及时保留并失败退出，不等待输入。
- `--on-error keep` 直接保留；`--on-error clean` 尝试清理本次创建且能够确认未被修改的内容。修改、替换、符号链接或无法核实的条目会保留；目录只在为空时删除，不递归删除其他内容。
- 预览和生成成功的清单在 stdout；错误、询问及清理结果在 stderr。`0` 表示成功，`2` 表示参数或生成前校验失败，`1` 表示文件操作或运行中途失败。清理成功后仍返回 `1`。

## 自定义和分享模板

复制完整的 `ta-module` 或 `ta-feature` 目录给同事，保留 `template.toml` 和整个 `files/`，也可将它们随项目存入 Git。使用者将命令中的模板路径换成本地副本路径即可，不需要模板平台账号、下载服务或脚本钩子。模板目录与输出目录不能互相包含。

```text
my-template/
├── template.toml
└── files/
    └── {{name}}.txt.tmpl
```

描述文件使用 `schema_version = 1`，声明名称、变量说明及可选字符串默认值；完整规则见 [Spec](spec.md#r13-模板描述文件)。`.tmpl` 文件以 UTF-8 读取，单次替换 `{{name}}` 并移除末尾一个 `.tmpl`；其他文件内容按原字节复制，名称仍参与替换。文本保留原有 LF/CRLF，不自动转换。示例 Vue 中的 `\{{ message }}` 输出为字面的 `{{ message }}`。

不支持条件、循环、表达式或远程下载。脚本文件只是普通输出资源，生成器不会执行。空目录可用于本地模板，但 Git 不跟踪空目录，分享时应确认它们仍存在；不要用占位文件冒充无需生成的内容。随仓库提供的示例文件通过 `.gitattributes` 固定为 LF，生成器自身仍保留用户模板的原始换行。

## 验收状态

本地 CLI 验收覆盖模块和功能生成、中文名称、默认值和显式值、同事复制模板、引用路径、预览零写入和重复生成保护；通用回归还覆盖字节/换行、脚本不执行、ASCII/Unicode 冲突及失败策略。

CI 的同一 check job 在 Windows、macOS、Linux 执行完整行为测试和 locked 构建，独立 audit gate 保留。[CI run 47983128429](https://github.com/Orangex-position0/saien/actions/runs/47983128429) 已在 Windows、macOS、Linux 分别通过 63、70、71 个测试，各系统的格式、Clippy 和 release 构建及独立 audit 均通过。平台条件测试（Windows 非法名称和未配对代理项、Linux 非法原始字节源文件名、Unix 权限/文件大小限制等）只在对应系统运行，缺少符号链接权限时测试失败，不静默跳过。
