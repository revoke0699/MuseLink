import { useEffect, useState, type FormEvent } from "react";
import { ExternalLink } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import type { Translate } from "@/lib/i18n";
type Message = Parameters<Translate>[0];
import { api, errorText, type EntryKind, type EntryView } from "./api";
import { CopyButton, useConfirm } from "./shared";

const kinds: [EntryKind, Message][] = [
  ["tailscale", "Tailscale Funnel（公网）"],
  ["tailscale_serve", "Tailscale Serve（仅 Tailscale 网络内）"],
  ["cloudflare_named", "Cloudflare 命名隧道（公网）"],
];
const stateLabels: Record<EntryView["status"]["state"], Message> = {
  off: "未启用", starting: "正在启动", online: "已连通", waiting: "正在连接",
  login_required: "等待登录", error: "无法启动", unavailable: "组件不可用",
};

export default function EntryCard({ entry, reload }: { entry: EntryView | null; reload: () => Promise<void> }) {
  const { t, diagnostic } = useLanguage();
  const confirm = useConfirm();
  const [draft, setDraft] = useState<EntryView["config"] | null>(null);
  const [token, setToken] = useState("");
  const [authKey, setAuthKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { if (entry && !draft) setDraft(entry.config); }, [entry, draft]);
  if (!entry || !draft) return null;

  const cloudflare = draft.kind === "cloudflare_named";
  const publicKind = draft.kind !== "tailscale_serve";
  const available = cloudflare ? entry.cloudflared_available : entry.tailscale_available;
  const { status } = entry;
  const applied = entry.config.enabled && entry.config.kind === draft.kind;
  const agentUrl = status.url ? `${status.url.replace(/\/$/, "")}/agent/v1` : null;
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api("PUT", "/entry", {
        ...draft,
        cloudflare_token: cloudflare && token.trim() ? token.trim() : null,
        tailscale_auth_key: !cloudflare && authKey.trim() ? authKey.trim() : null,
      });
      setToken(""); setAuthKey("");
      toast.success(t("入口设置已保存"));
      await reload();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  const signOut = () => confirm.ask(t("退出 Tailscale 登录？"), t("入口会停止，再次使用需要重新登录。"), t("退出 Tailscale 登录"), async () => {
    await api("POST", "/entry/tailscale/logout");
    await reload();
  });

  return <Card>
    <CardHeader>
      <CardTitle className="flex flex-wrap items-center gap-2">
        {t("对外入口")}
        <Badge variant={status.state === "online" ? "secondary" : status.state === "error" || status.state === "unavailable" ? "warning" : "outline"}>{t(stateLabels[status.state])}</Badge>
        {entry.config.enabled && entry.config.kind !== "tailscale_serve" ? <Badge variant="danger">{t("公网")}</Badge> : null}
      </CardTitle>
      <CardDescription>{t("让 Muse 从外部访问网关。入口只转发 Muse 接口，管理后台不会经它对外开放。")}</CardDescription>
    </CardHeader>
    <CardContent className="flex flex-col gap-4">
      {applied && agentUrl ? <div className="flex flex-wrap items-center gap-2">
        <code className="min-w-0 flex-1 rounded-md border bg-muted/40 p-3 font-mono text-xs break-all">{agentUrl}</code>
        <CopyButton text={agentUrl} label={t("复制地址")} />
      </div> : null}
      {applied && status.state === "login_required" ? <Notice title={t("需要登录 Tailscale")} tone="warning">
        <p>{t("在浏览器打开下面的链接，把这个网关加入你的 Tailscale 网络。登录后入口会自动启动。")}</p>
        {status.auth_url ? <p className="mt-2"><Button asChild variant="outline" size="sm"><a href={status.auth_url} target="_blank" rel="noreferrer"><ExternalLink data-icon="inline-start" />{t("打开登录链接")}</a></Button></p> : null}
      </Notice> : null}
      {applied && (status.diagnostic || status.note) && status.state !== "online" ? <Notice title={t(stateLabels[status.state])} tone={status.state === "error" ? "error" : undefined}>{diagnostic(status.diagnostic ?? status.note)}</Notice> : null}
      <form className="max-w-md" onSubmit={event => void submit(event)}>
        <FieldGroup>
          <Field orientation="horizontal">
            <Switch id="entry-enabled" checked={draft.enabled} onCheckedChange={enabled => setDraft({ ...draft, enabled })} />
            <FieldLabel htmlFor="entry-enabled">{t("启用对外入口")}</FieldLabel>
          </Field>
          <Field>
            <FieldLabel htmlFor="entry-kind">{t("渠道")}</FieldLabel>
            <Select value={draft.kind} onValueChange={value => setDraft({ ...draft, kind: value as EntryKind })}>
              <SelectTrigger id="entry-kind"><SelectValue /></SelectTrigger>
              <SelectContent><SelectGroup>{kinds.map(([kind, label]) => <SelectItem key={kind} value={kind}>{t(label)}</SelectItem>)}</SelectGroup></SelectContent>
            </Select>
            {publicKind ? <FieldDescription>{t("公网入口对任何知道地址的人可见，访问仍需要令牌。")}</FieldDescription> : null}
          </Field>
          {!available ? <Notice title={t("组件不可用")} tone="warning">{t("这个镜像没有内置所选渠道的组件。")}</Notice> : null}
          {cloudflare ? <>
            <Field>
              <FieldLabel htmlFor="entry-token">{t("隧道令牌")}</FieldLabel>
              <Input id="entry-token" type="password" value={token} onChange={event => setToken(event.target.value)} autoComplete="off" required={!entry.has_cloudflare_token} />
              <FieldDescription>{entry.has_cloudflare_token ? t("已保存令牌，留空表示继续使用。") : t("在 Cloudflare Zero Trust 创建隧道后复制令牌，也可以直接粘贴整条安装命令。")}</FieldDescription>
            </Field>
            <Field>
              <FieldLabel htmlFor="entry-hostname">{t("公开域名")}</FieldLabel>
              <Input id="entry-hostname" value={draft.hostname} onChange={event => setDraft({ ...draft, hostname: event.target.value })} placeholder="muse.example.com" autoComplete="off" required />
              <FieldDescription>{t("填写在 Cloudflare 隧道里配置的公开主机名，并把它的服务地址设为 {0}。", `http://127.0.0.1:${entry.port}`)}</FieldDescription>
            </Field>
          </> : <>
            <Field>
              <FieldLabel htmlFor="entry-port">{t("HTTPS 端口")}</FieldLabel>
              <Input id="entry-port" type="number" min={1} max={65535} value={draft.https_port} onChange={event => setDraft({ ...draft, https_port: Number(event.target.value) })} required />
              {draft.kind === "tailscale" ? <FieldDescription>{t("Funnel 只支持 443、8443 和 10000。")}</FieldDescription> : null}
            </Field>
            <Field>
              <FieldLabel htmlFor="entry-auth-key">{t("授权密钥（可选）")}</FieldLabel>
              <Input id="entry-auth-key" type="password" value={authKey} onChange={event => setAuthKey(event.target.value)} autoComplete="off" />
              <FieldDescription>{t("只在这次登录时使用，不会保存。留空则用登录链接完成登录。")}</FieldDescription>
            </Field>
          </>}
          {error ? <Notice title={t("操作未完成")} error>{diagnostic(error)}</Notice> : null}
          <div className="flex flex-wrap gap-2">
            <Button type="submit" disabled={busy}>{busy ? t("正在处理…") : t("保存并应用")}</Button>
            {!cloudflare && entry.tailscale_available ? <Button type="button" variant="outline" disabled={busy} onClick={signOut}>{t("退出 Tailscale 登录")}</Button> : null}
          </div>
        </FieldGroup>
      </form>
    </CardContent>
    {confirm.dialog}
  </Card>;
}
