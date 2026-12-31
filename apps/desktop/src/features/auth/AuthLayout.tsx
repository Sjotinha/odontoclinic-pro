import { motion } from "motion/react";
import { CalendarDays, FileHeart, ShieldCheck, WifiOff } from "lucide-react";
import type { ReactNode } from "react";
import { BrandMark } from "../../components/Logo";

const HIGHLIGHTS = [
  { icon: CalendarDays, title: "Agenda e prontuário integrados", text: "Consultas, evolução clínica, odontograma e documentos em um só fluxo." },
  { icon: FileHeart, title: "Documentos clínicos offline", text: "Termos, receituário, atestados e orçamentos em PDF, sem depender da internet." },
  { icon: ShieldCheck, title: "Segurança de nível clínico", text: "Banco SQLCipher, Argon2id, trilha de auditoria imutável e perfis de acesso." },
  { icon: WifiOff, title: "Portátil e 100% offline", text: "Rode direto do pendrive: executável, banco e backups sempre juntos." },
];

export function AuthLayout({
  children,
  stepLabel,
  version,
}: {
  children: ReactNode;
  stepLabel: string;
  version?: string;
}) {
  return (
    <div className="auth-backdrop relative flex h-full w-full overflow-hidden">
      {/* Painel de marca */}
      <aside className="brand-panel relative hidden w-[44%] max-w-[600px] shrink-0 flex-col justify-between overflow-hidden p-10 text-white lg:flex xl:p-12">
        <div className="pointer-events-none absolute -right-24 -top-24 size-80 rounded-full border border-white/10" />
        <div className="pointer-events-none absolute -right-10 top-10 size-56 rounded-full border border-white/10" />
        <div className="pointer-events-none absolute -bottom-28 -left-20 size-96 rounded-full bg-white/5 blur-2xl" />

        <div className="relative flex items-center gap-3">
          <BrandMark size={46} className="shadow-black/20 ring-white/40" />
          <div className="leading-tight">
            <div className="text-[18px] font-semibold tracking-tight">OdontoClinic Pro</div>
            <div className="text-[11px] font-medium uppercase tracking-[0.22em] text-white/65">Gestão clínica odontológica</div>
          </div>
        </div>

        <div className="relative max-w-md">
          <div className="mb-4 inline-flex items-center gap-2 rounded-full border border-white/20 bg-white/10 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.16em] text-white/85">
            <span className="size-1.5 rounded-full bg-emerald-300" />
            Portable First · Cloud Ready
          </div>
          <h1 className="text-[34px] font-semibold leading-[1.12] tracking-tight xl:text-[40px]">
            Toda a clínica em um só lugar, mesmo sem internet.
          </h1>
          <p className="mt-4 text-[15px] leading-relaxed text-white/75">
            OdontoClinic Pro centraliza agenda, prontuário, orçamentos, documentos e financeiro com a segurança que uma clínica
            odontológica precisa.
          </p>

          <ul className="mt-9 space-y-5">
            {HIGHLIGHTS.map(({ icon: Icon, title, text }) => (
              <li key={title} className="flex gap-3.5">
                <span className="mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-white/10">
                  <Icon className="size-[18px] text-teal-200" aria-hidden="true" />
                </span>
                <div>
                  <div className="text-[14px] font-semibold text-white">{title}</div>
                  <div className="mt-0.5 text-[12.5px] leading-relaxed text-white/65">{text}</div>
                </div>
              </li>
            ))}
          </ul>
        </div>

        <div className="relative flex items-center gap-5 text-[11.5px] font-medium text-white/55">
          <span>SQLCipher 256 bits</span>
          <span className="size-1 rounded-full bg-white/30" />
          <span>Argon2id</span>
          <span className="size-1 rounded-full bg-white/30" />
          <span>Auditoria imutável</span>
        </div>
      </aside>

      {/* Área de conteúdo */}
      <main className="relative flex min-w-0 flex-1 flex-col overflow-y-auto">
        <header className="flex items-center justify-between px-6 pt-6 sm:px-10 lg:px-12">
          <div className="flex items-center gap-2.5 lg:hidden">
            <BrandMark size={34} />
            <span className="text-[15px] font-semibold tracking-tight text-ink">OdontoClinic Pro</span>
          </div>
          <div className="ml-auto flex items-center gap-2">
            {version ? <span className="tnum rounded-full border border-border bg-surface/70 px-2.5 py-1 text-[11px] font-medium text-muted">v{version}</span> : null}
            <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-surface/70 px-2.5 py-1 text-[11px] font-medium text-muted">
              <ShieldCheck className="size-3.5 text-emerald-600" aria-hidden="true" />
              Ambiente local protegido
            </span>
          </div>
        </header>

        <div className="flex flex-1 items-center justify-center px-6 py-8 sm:px-10 lg:px-12">
          <motion.div
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
            className="w-full max-w-[520px]"
          >
            <div className="mb-5">
              <div className="text-[11px] font-semibold uppercase tracking-[0.2em] text-primary">{stepLabel}</div>
            </div>
            {children}
          </motion.div>
        </div>

        <footer className="px-6 pb-5 text-center text-[11.5px] text-muted sm:px-10 lg:px-12">
          Seus dados ficam somente neste computador e neste pendrive. Nada é enviado para a nuvem.
        </footer>
      </main>
    </div>
  );
}
