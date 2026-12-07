import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { LogOut } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Toaster } from "@/components/ui/sonner";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Notice } from "@/components/feedback";
import { detectBrowserLanguage, LanguageProvider, useLanguage, type Language } from "@/lib/i18n";
import { api, errorText, setCsrf, setUnauthorizedHandler, usePoll, type Overview, type Session } from "./api";
import Hosts from "./hosts";
import Tokens from "./tokens";
import ApprovalsPage from "./approvals";
import Logs from "./logs";
import Settings from "./settings";

const languageKey = "muselink-admin:language";
const languages: [Language, string][] = [["zh-CN", "简体中文"], ["en", "English"], ["ja", "日本語"], ["ko", "한국어"]];
const pages = [["hosts", "主机"], ["tokens", "令牌"], ["approvals", "审批"], ["logs", "日志"], ["settings", "设置"]] as const;

function storedLanguage(): Language | null {
  try {
    const value = localStorage.getItem(languageKey);
    return languages.some(([code]) => code === value) ? value as Language : null;
  } catch {
    return null;
  }
}

export default function AdminApp() {
  const [language, setLanguage] = useState<Language>(() => storedLanguage() ?? detectBrowserLanguage());
  const choose = (next: Language) => {
    setLanguage(next);
    try { localStorage.setItem(languageKey, next); } catch { /* 存储不可用时仅本次生效 */ }
  };
  return <LanguageProvider language={language}>
    <TooltipProvider><Shell language={language} setLanguage={choose} /></TooltipProvider>
    <Toaster />
  </LanguageProvider>;
}

function LanguageSelect({ language, setLanguage }: { language: Language; setLanguage: (l: Language) => void }) {
  const { t } = useLanguage();
  return <Select value={language} onValueChange={value => setLanguage(value as Language)}>
    <SelectTrigger size="sm" aria-label={t("界面语言")}><SelectValue /></SelectTrigger>
    <SelectContent><SelectGroup>{languages.map(([code, label]) => <SelectItem key={code} value={code}>{label}</SelectItem>)}</SelectGroup></SelectContent>
  </Select>;
}

function Shell({ language, setLanguage }: { language: Language; setLanguage: (l: Language) => void }) {
  const { t } = useLanguage();
  const [session, setSession] = useState<Session | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      const next = await api<Session>("GET", "/session");
      setCsrf(next.csrf);
      setSession(next);
      setLoadError(null);
    } catch (e) {
      setLoadError(errorText(e));
    }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);
  useEffect(() => {
    setUnauthorizedHandler(() => setSession(current => current ? { ...current, authenticated: false, csrf: null } : current));
    return () => setUnauthorizedHandler(null);
  }, []);
  const picker = <LanguageSelect language={language} setLanguage={setLanguage} />;
  if (!session) return <main className="app-shell flex min-h-dvh flex-col justify-center gap-4 py-10">
    {loadError ? <Notice title={t("无法连接 MuseLink 服务")} error>{loadError}</Notice> : <Skeleton className="h-48 w-full" />}
  </main>;
  if (!session.authenticated) return <SignIn session={session} picker={picker} done={refresh} />;
  return <Console session={session} picker={picker} signedOut={refresh} />;
}

function SignIn({ session, picker, done }: { session: Session; picker: React.ReactNode; done: () => Promise<void> }) {
  const { t } = useLanguage();
  const setup = !session.configured;
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const mismatch = setup && repeat.length > 0 && repeat !== password;
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || mismatch) return;
    setBusy(true);
    setError(null);
    try {
      await api("POST", setup ? "/setup" : "/login", setup ? { setup_code: code, password } : { password });
      await done();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return <main className="mx-auto flex min-h-dvh w-full max-w-md flex-col justify-center gap-4 p-6">
    <div className="flex items-center justify-between gap-3">
      <div className="flex items-center gap-3"><h1 className="text-xl leading-7 font-semibold">{t("MuseLink")}</h1><Badge variant="outline">{t("服务端")}</Badge></div>
      {picker}
    </div>
    <Card>
      <CardHeader>
        <CardTitle>{setup ? t("设置管理员口令") : t("登录管理后台")}</CardTitle>
        <CardDescription>{setup ? t("首次使用需要设置管理员口令。初始化码打印在容器日志里。") : t("使用管理员口令登录。")}</CardDescription>
      </CardHeader>
      <CardContent>
        <form onSubmit={event => void submit(event)}>
          <FieldGroup>
            {setup ? <Field>
              <FieldLabel htmlFor="setup-code">{t("初始化码")}</FieldLabel>
              <Input id="setup-code" value={code} onChange={event => setCode(event.target.value)} autoComplete="off" required />
            </Field> : null}
            <Field>
              <FieldLabel htmlFor="password">{t("管理员口令")}</FieldLabel>
              <Input id="password" type="password" value={password} onChange={event => setPassword(event.target.value)} autoComplete={setup ? "new-password" : "current-password"} minLength={setup ? 10 : undefined} required autoFocus={!setup} />
              {setup ? <FieldDescription>{t("至少 10 个字符。")}</FieldDescription> : null}
            </Field>
            {setup ? <Field data-invalid={mismatch || undefined}>
              <FieldLabel htmlFor="password-repeat">{t("再次输入口令")}</FieldLabel>
              <Input id="password-repeat" type="password" value={repeat} onChange={event => setRepeat(event.target.value)} autoComplete="new-password" aria-invalid={mismatch || undefined} required />
              {mismatch ? <FieldDescription>{t("两次输入的口令不一致。")}</FieldDescription> : null}
            </Field> : null}
            {error ? <Notice title={t("操作未完成")} error>{error}</Notice> : null}
            <Button type="submit" disabled={busy || mismatch}>{busy ? t("正在处理…") : setup ? t("保存并登录") : t("登录")}</Button>
          </FieldGroup>
        </form>
      </CardContent>
    </Card>
  </main>;
}

function Console({ session, picker, signedOut }: { session: Session; picker: React.ReactNode; signedOut: () => Promise<void> }) {
  const { t } = useLanguage();
  const [page, setPage] = useState<string>(() => {
    const hash = window.location.hash.slice(1);
    return pages.some(([value]) => value === hash) ? hash : "hosts";
  });
  const overview = usePoll<Overview>("/overview", 5000);
  const pending = overview.data?.pending ?? 0;
  const select = (next: string) => {
    setPage(next);
    window.history.replaceState(null, "", `#${next}`);
  };
  const logout = async () => {
    try { await api("POST", "/logout"); } catch (e) { toast.error(errorText(e)); }
    await signedOut();
  };
  const summary = useMemo(() => overview.data
    ? t("{0} 台主机 · {1} 个令牌", overview.data.hosts_enabled, overview.data.tokens_enabled)
    : "", [overview.data, t]);
  return <main className="flex min-h-dvh flex-col">
    <header className="app-shell app-header flex shrink-0 flex-wrap items-center justify-between gap-3">
      <div className="flex min-w-0 flex-col gap-2">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-xl leading-7 font-semibold">{t("MuseLink")}</h1>
          <Badge variant="outline">{t("服务端")}</Badge>
          <Badge variant="outline">v{session.version}</Badge>
        </div>
        <p className="text-caption text-muted-foreground" role="status">{summary}</p>
      </div>
      <div className="flex items-center gap-2">
        {picker}
        <Button variant="outline" size="sm" onClick={() => void logout()}><LogOut data-icon="inline-start" />{t("退出登录")}</Button>
      </div>
    </header>
    <Tabs value={page} onValueChange={select} className="min-h-0 flex-1 gap-0">
      <nav className="app-shell app-navigation shrink-0" aria-label={t("主导航")}>
        <TabsList className="grid h-10 w-full grid-cols-5">{pages.map(([value, label]) => <TabsTrigger key={value} value={value} className="min-w-0 px-1.5 text-xs sm:text-sm">
          <span className="inline-flex min-w-0 items-center justify-center gap-1.5">
            <span className="truncate">{t(label)}</span>
            {value === "approvals" && pending > 0 ? <Badge variant="warning">{pending}</Badge> : null}
          </span>
        </TabsTrigger>)}</TabsList>
      </nav>
      <div className="app-shell app-page flex flex-col gap-4">
        {pending > 0 && page !== "approvals" ? <Notice title={t("有 {0} 条命令等待审批", pending)} tone="warning">
          <Button size="sm" variant="outline" onClick={() => select("approvals")}>{t("前往审批")}</Button>
        </Notice> : null}
        <TabsContent value="hosts"><Hosts overview={overview.data} changed={overview.reload} /></TabsContent>
        <TabsContent value="tokens"><Tokens changed={overview.reload} /></TabsContent>
        <TabsContent value="approvals"><ApprovalsPage active={page === "approvals"} changed={overview.reload} /></TabsContent>
        <TabsContent value="logs"><Logs active={page === "logs"} /></TabsContent>
        <TabsContent value="settings"><Settings overview={overview.data} /></TabsContent>
      </div>
    </Tabs>
  </main>;
}
