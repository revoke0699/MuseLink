import { useState, type FormEvent } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { api, errorText, usePoll, type EntryView, type Overview } from "./api";
import EntryCard from "./entry";
import { CopyButton } from "./shared";

export default function Settings({ overview }: { overview: Overview | null }) {
  const { t } = useLanguage();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [repeat, setRepeat] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const mismatch = repeat.length > 0 && repeat !== next;
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (mismatch) return;
    setBusy(true);
    setError(null);
    try {
      await api("POST", "/password", { current, new: next });
      toast.success(t("口令已修改，其他浏览器的登录已失效"));
      setCurrent(""); setNext(""); setRepeat("");
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  const entry = usePoll<EntryView>("/entry", 3000);
  const agentUrl = `${window.location.origin}/agent/v1`;
  return <div className="page-stack">
    <Card>
      <CardHeader>
        <CardTitle>{t("接入 Muse")}</CardTitle>
        <CardDescription>{t("把接口地址和一个令牌交给 Muse。它会先读取 /guide 了解用法。")}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <code className="min-w-0 flex-1 rounded-md border bg-muted/40 p-3 font-mono text-xs break-all">{agentUrl}</code>
          <CopyButton text={agentUrl} label={t("复制地址")} />
        </div>
        <Notice title={t("对外访问请使用 HTTPS")} tone="warning">{t("容器本身只提供 HTTP。需要从外部访问时，请启用下方的对外入口，不要把端口直接暴露到公网。")}</Notice>
        <dl className="detail-grid">
          <div><dt className="text-muted-foreground">{t("监听地址")}</dt><dd className="font-mono text-xs">{overview?.listen ?? "…"}</dd></div>
          <div><dt className="text-muted-foreground">{t("版本")}</dt><dd className="font-mono text-xs">{overview ? `v${overview.version}` : "…"}</dd></div>
          <div><dt className="text-muted-foreground">{t("网关私钥位置")}</dt><dd className="font-mono text-xs break-all">{overview?.key_path ?? "…"}</dd></div>
        </dl>
      </CardContent>
    </Card>
    <EntryCard entry={entry.data} reload={entry.reload} />
    <Card>
      <CardHeader>
        <CardTitle>{t("修改管理员口令")}</CardTitle>
        <CardDescription>{t("修改后，其他浏览器上的登录会立即失效。")}</CardDescription>
      </CardHeader>
      <CardContent>
        <form className="max-w-md" onSubmit={event => void submit(event)}>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="password-current">{t("当前口令")}</FieldLabel>
              <Input id="password-current" type="password" value={current} onChange={event => setCurrent(event.target.value)} autoComplete="current-password" required />
            </Field>
            <Field>
              <FieldLabel htmlFor="password-new">{t("新口令")}</FieldLabel>
              <Input id="password-new" type="password" value={next} onChange={event => setNext(event.target.value)} autoComplete="new-password" minLength={10} required />
              <FieldDescription>{t("至少 10 个字符。")}</FieldDescription>
            </Field>
            <Field data-invalid={mismatch || undefined}>
              <FieldLabel htmlFor="password-new-repeat">{t("再次输入口令")}</FieldLabel>
              <Input id="password-new-repeat" type="password" value={repeat} onChange={event => setRepeat(event.target.value)} autoComplete="new-password" aria-invalid={mismatch || undefined} required />
              {mismatch ? <FieldDescription>{t("两次输入的口令不一致。")}</FieldDescription> : null}
            </Field>
            {error ? <Notice title={t("操作未完成")} error>{error}</Notice> : null}
            <div><Button type="submit" disabled={busy || mismatch}>{busy ? t("正在处理…") : t("修改口令")}</Button></div>
          </FieldGroup>
        </form>
      </CardContent>
    </Card>
  </div>;
}
