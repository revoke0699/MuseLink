import { useState } from "react";
import { ShieldCheck } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty";
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { api, errorText, usePoll, type Approvals, type Job, type JobStatus } from "./api";
import { formatWhen } from "./shared";

const statusLabels = {
  pending_approval: "等待审批", running: "执行中", completed: "已完成", failed: "失败",
  denied: "已拒绝", expired: "已过期", cancelled: "已取消", timed_out: "超时",
} as const satisfies Record<JobStatus, string>;
const viaLabels = { auto: "只读命令自动放行", grant: "限时免审批", admin: "管理员批准" } as const;
const grantChoices = ["0", "15", "60", "240"] as const;

function TierBadge({ tier }: { tier: Job["tier"] }) {
  const { t } = useLanguage();
  if (tier === "high") return <Badge variant="danger">{t("高风险")}</Badge>;
  if (tier === "normal") return <Badge variant="warning">{t("会修改系统")}</Badge>;
  return <Badge variant="outline">{t("只读")}</Badge>;
}

function CommandBlock({ job }: { job: Job }) {
  const { t } = useLanguage();
  return <div className="flex flex-col gap-2">
    <pre className="max-h-48 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs whitespace-pre-wrap break-all">{job.command}</pre>
    {job.cwd ? <p className="text-caption text-muted-foreground">{t("工作目录：{0}", job.cwd)}</p> : null}
    {job.reason ? <p className="text-sm">{t("理由：{0}", job.reason)}</p> : null}
  </div>;
}

export default function ApprovalsPage({ active, changed }: { active: boolean; changed: () => Promise<void> }) {
  const { t, language } = useLanguage();
  const approvals = usePoll<Approvals>("/approvals", 2500, active);
  const [grant, setGrant] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [expanded, setExpanded] = useState<string | null>(null);
  const act = async (key: string, run: () => Promise<unknown>, done: string) => {
    setBusy(key);
    try {
      await run();
      toast.success(done);
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      setBusy(null);
      await Promise.all([approvals.reload(), changed()]);
    }
  };
  const decide = (job: Job, approve: boolean) => act(
    job.id,
    () => api("POST", `/approvals/${job.id}/decide`, { approve, grant_minutes: approve && job.tier === "normal" ? Number(grant[job.id] ?? "0") : 0 }),
    approve ? t("已批准，命令开始执行") : t("已拒绝"),
  );
  const data = approvals.data;
  return <div className="page-stack">
    {approvals.error ? <Notice title={t("操作未完成")} error>{approvals.error}</Notice> : null}
    <Card>
      <CardHeader>
        <CardTitle>{t("等待审批")}</CardTitle>
        <CardDescription>{t("只读命令会直接执行；会修改系统的命令在这里等你批准，高风险命令每次都要单独批准。")}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {data && data.pending.length === 0 ? <Empty>
          <EmptyHeader><EmptyMedia variant="icon"><ShieldCheck /></EmptyMedia><EmptyTitle>{t("没有等待审批的命令")}</EmptyTitle><EmptyDescription>{t("Muse 提交需要批准的命令后会出现在这里。")}</EmptyDescription></EmptyHeader>
        </Empty> : null}
        {data?.pending.map(job => <div key={job.id} className="flex flex-col gap-3 rounded-lg border p-4">
          <div className="flex flex-wrap items-center gap-2">
            <TierBadge tier={job.tier} />
            <span className="font-medium">{job.host_name}</span>
            <Badge variant="outline">{job.token_label}</Badge>
            {job.risk_tags.map(tag => <Badge key={tag} variant="secondary" className="font-mono">{tag}</Badge>)}
            <span className="text-caption text-muted-foreground">{formatWhen(job.created_at, language)}</span>
          </div>
          <CommandBlock job={job} />
          <div className="flex flex-wrap items-center justify-end gap-2">
            {job.tier === "normal" ? <Select value={grant[job.id] ?? "0"} onValueChange={value => setGrant(current => ({ ...current, [job.id]: value }))}>
              <SelectTrigger size="sm" aria-label={t("批准范围")}><SelectValue /></SelectTrigger>
              <SelectContent><SelectGroup>{grantChoices.map(minutes => <SelectItem key={minutes} value={minutes}>{minutes === "0" ? t("仅本次") : t("并在 {0} 分钟内免审批", minutes)}</SelectItem>)}</SelectGroup></SelectContent>
            </Select> : null}
            <Button size="sm" variant="outline" disabled={busy !== null} onClick={() => void decide(job, false)}>{t("拒绝")}</Button>
            <Button size="sm" variant={job.tier === "high" ? "danger" : "warning"} disabled={busy !== null} onClick={() => void decide(job, true)}>{job.tier === "high" ? t("批准高风险命令") : t("批准")}</Button>
          </div>
        </div>)}
      </CardContent>
    </Card>
    {data && data.grants.length > 0 ? <Card>
      <CardHeader>
        <CardTitle>{t("限时免审批")}</CardTitle>
        <CardDescription>{t("有效期内，该令牌在这台主机上会修改系统的命令不再逐条审批；高风险命令仍需批准。")}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {data.grants.map(item => <div key={item.id} className="flex flex-wrap items-center justify-between gap-3 rounded-lg border p-4">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="warning">{item.token_label}</Badge>
            <span className="font-mono text-xs">{item.host}</span>
            <span className="text-caption text-muted-foreground">{t("到期：{0}", formatWhen(item.expires_at, language))}</span>
          </div>
          <Button size="sm" variant="outline" disabled={busy !== null} onClick={() => void act(item.id, () => api("DELETE", `/grants/${item.id}`), t("已收回"))}>{t("收回")}</Button>
        </div>)}
      </CardContent>
    </Card> : null}
    <Card>
      <CardHeader>
        <CardTitle>{t("最近的命令")}</CardTitle>
        <CardDescription>{t("服务重启后这里会清空，完整记录见日志。")}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-2">
        {data && data.recent.length === 0 ? <p className="text-sm text-muted-foreground">{t("暂无记录")}</p> : null}
        {data?.recent.map(job => {
          const open = expanded === job.id;
          const failed = job.status !== "completed" && job.status !== "running" || (job.exit_code ?? 0) !== 0;
          return <div key={job.id} className="flex flex-col gap-3 rounded-lg border p-3">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant={job.status === "running" ? "default" : failed ? "secondary" : "outline"}>{t(statusLabels[job.status])}{job.exit_code !== null ? ` · ${job.exit_code}` : ""}</Badge>
              <TierBadge tier={job.tier} />
              <span className="text-sm font-medium">{job.host_name}</span>
              <code className="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">{job.command}</code>
              {job.status === "running" ? <Button size="sm" variant="outline" disabled={busy !== null} onClick={() => void act(job.id, () => api("POST", `/jobs/${job.id}/cancel`), t("已请求中止"))}>{t("中止")}</Button> : null}
              <Button size="sm" variant="ghost" aria-expanded={open} onClick={() => setExpanded(open ? null : job.id)}>{open ? t("收起") : t("详情")}</Button>
            </div>
            {open ? <div className="flex flex-col gap-2">
              <CommandBlock job={job} />
              <p className="text-caption text-muted-foreground">{job.token_label} · {formatWhen(job.created_at, language)}{job.approved_via ? ` · ${t(viaLabels[job.approved_via])}` : ""}</p>
              {job.error ? <Notice title={t(statusLabels[job.status])} error>{job.error}</Notice> : null}
              {job.stdout ? <pre className="max-h-64 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs whitespace-pre-wrap break-all">{job.stdout}</pre> : null}
              {job.stderr ? <pre className="max-h-64 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs whitespace-pre-wrap break-all text-muted-foreground">{job.stderr}</pre> : null}
              {job.truncated ? <p className="text-caption text-muted-foreground">{t("输出过长，已截断。")}</p> : null}
            </div> : null}
          </div>;
        })}
      </CardContent>
    </Card>
  </div>;
}
