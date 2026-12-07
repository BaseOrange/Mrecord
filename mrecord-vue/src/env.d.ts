/// 由 vite.config.ts 的 `define` 在构建期注入，供诊断面板展示。
/// 声明为常量而非 `import.meta.env`，避免被误当成可变的环境变量。
declare const __APP_VERSION__: string
declare const __APP_BUILD_TIME__: string
