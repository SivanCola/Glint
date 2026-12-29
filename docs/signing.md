# macOS 签名与公证

Glint 的公开预览构建在没有开发者凭据时继续使用 ad-hoc 签名。正式候选构建必须在受保护的 `main` 上使用 Apple Developer Program 的 **Developer ID Application** 证书签名，并通过 Apple 公证与 Gatekeeper 实检。

## 凭据边界

每个项目使用独立证书。DeepZora 使用的 DeepZora Developer ID 证书不会用于 Glint。Apple 在同一开发者账号下允许一个团队同时保留五张 Developer ID Application 证书，因此 Glint 可以与 DeepZora 共用账号、分别持有证书。

签名证书私钥和 App Store Connect API Key 只保存在 Apple 与 GitHub Actions Secrets 中。不要把它们写入仓库、上传到 Release 或在日志及聊天中发送。GitHub 的仓库 Secrets 无法跨仓库读取，所以 DeepZora 的凭据不能由另一个仓库直接引用。

在 Glint 仓库配置以下五个 Secrets：

| Secret | 内容 |
| --- | --- |
| `APPLE_CERT_P12` | Glint 专用 Developer ID Application 证书与私钥导出的 `.p12`，再做 Base64 编码 |
| `APPLE_CERT_PASSWORD` | 导出 `.p12` 时设置的强密码 |
| `APPLE_API_KEY_P8` | Apple 为 Glint 公证创建的 App Store Connect API 私钥 `.p8`，再做 Base64 编码 |
| `APPLE_API_KEY_ID` | 上述 API Key 的 Key ID |
| `APPLE_API_ISSUER_ID` | 开发者团队的 Issuer ID |

Base64 内容只通过 GitHub 的 Secret 界面或受保护的 `gh secret set` 命令录入，不要把值写进命令历史或脚本文件。建议为 Glint 创建独立 API Key，使其可以独立撤销。

## 验证与打包

在 GitHub Actions 中从 `main` 手动运行 **macOS signed package** 工作流。工作流只生成可验证成品，不会创建标签或发布 Release。它在临时 keychain 中导入证书和解密 API Key，执行以下步骤：

1. 构建 arm64 Release 应用。
2. 使用 Developer ID Application 身份、Hardened Runtime 与安全时间戳签署 `Glint.app`。
3. 上传应用压缩包到 Apple，等待公证结果为 `Accepted`。
4. 将公证票据 stapled 到应用，执行 `stapler validate` 和 `spctl`。
5. 重新压缩包含离线票据的最终应用，生成 SHA-256，并上传签名包与不含凭据的诊断记录。
6. 删除临时 keychain、证书副本和 API 私钥。

本地已配置 `notarytool` 钥匙串 profile 时，可以这样执行公证验证：

```sh
export GLINT_SIGN_IDENTITY='Developer ID Application: 你的姓名或团队名 (TEAMID)'
export GLINT_NOTARY_PROFILE='glint-notary'
./tools/build-local --zip --notarize
```

本地只做 Developer ID 签名而不公证时，可使用 `./tools/build-local --zip` 并设置 `GLINT_SIGN_IDENTITY`。未设置该变量时继续生成本地 ad-hoc 测试包。

签名包发布前，应确认 `codesign -dvvv` 显示 `Authority=Developer ID Application`、`TeamIdentifier` 为有效团队且不是 `not set`，并确认公证提交为 `Accepted`。发布说明只对实际完成这一步的附件移除 Gatekeeper 警告，早期 ad-hoc 预发布包仍保留原签名说明。
