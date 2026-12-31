import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, FileSignature, Save, ShieldAlert } from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  Field,
  Input,
  SegmentedControl,
  Select,
  Switch,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import {
  ANAMNESIS_CFO_BLOCKS,
  ANAMNESIS_CFO_MODES,
  ANAMNESIS_DECLARATION_DEFAULT_TEXT,
  ANAMNESIS_INVENTORY_TEXT_FIELDS,
  capacityLabel,
  SIGNER_TYPE_OPTIONS,
  SIGNED_MODE_OPTIONS,
} from "../../lib/cfo";
import { bloodPressureError, isValidToothCode } from "../../lib/clinical";
import type { Anamnesis, Dentist, Patient, PatientRetention, Session } from "../../lib/types";
import { SignaturePad } from "./SignaturePad";

type SignedMode = "NONE" | "PAPER" | "SCREEN";

function splitTeeth(raw: string): string[] {
  const parts = raw
    .split(/[\s,;]+/)
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
  const out: string[] = [];
  for (const p of parts) {
    if (isValidToothCode(p) && !out.includes(p)) out.push(p);
  }
  return out;
}

/**
 * Formulário de anamnese no padrão CFO: 17 blocos, inventário odontológico,
 * declaração de veracidade e assinatura conforme capacidade civil.
 * O backend Rust valida as chaves, a política de assinatura e a imutabilidade.
 */
export function AnamnesisCfoForm({
  patient,
  session,
  dentists,
  onSaved,
  onCancel,
}: {
  patient: Patient;
  session: Session;
  dentists: Dentist[];
  onSaved: (saved: Anamnesis) => void;
  onCancel: () => void;
}) {
  const toast = useToast();
  const [mode, setMode] = useState("COMPLETE");
  const [blocks, setBlocks] = useState<Record<string, string>>({});
  const [inventory, setInventory] = useState<Record<string, string>>({
    estado_denticao: "",
    restauracoes: "",
    protese: "",
    aparelho: "",
    observacoes: "",
  });
  const [presentes, setPresentes] = useState("");
  const [ausentes, setAusentes] = useState("");
  const [dentistId, setDentistId] = useState(session.user?.dentist_id ?? "");
  const [bloodPressure, setBloodPressure] = useState("");
  const [chiefComplaint, setChiefComplaint] = useState("");
  const [observations, setObservations] = useState("");
  const [prefilledByPatient, setPrefilledByPatient] = useState(false);

  const [accepted, setAccepted] = useState(false);
  const [declarationText, setDeclarationText] = useState(ANAMNESIS_DECLARATION_DEFAULT_TEXT);
  const [place, setPlace] = useState("");
  const [signerType, setSignerType] = useState("PATIENT");
  const [signerName, setSignerName] = useState(patient.nome_completo);
  const [signerDocument, setSignerDocument] = useState(patient.cpf ?? "");
  const [responsibleName, setResponsibleName] = useState("");
  const [responsibleDocument, setResponsibleDocument] = useState("");
  const [witnessName, setWitnessName] = useState("");
  const [witnessDocument, setWitnessDocument] = useState("");
  const [fingerprintCollected, setFingerprintCollected] = useState(false);

  const [signedMode, setSignedMode] = useState<SignedMode>("NONE");
  const [signature, setSignature] = useState("");
  const [retention, setRetention] = useState<PatientRetention | null>(null);
  const [retentionError, setRetentionError] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const hadDraftRef = useRef(false);

  interface CfoDraft {
    mode: string;
    blocks: Record<string, string>;
    inventory: Record<string, string>;
    presentes: string;
    ausentes: string;
    dentistId: string;
    bloodPressure: string;
    chiefComplaint: string;
    observations: string;
    prefilledByPatient: boolean;
    accepted: boolean;
    declarationText: string;
    place: string;
    signerType: string;
    signerName: string;
    signerDocument: string;
    responsibleName: string;
    responsibleDocument: string;
    witnessName: string;
    witnessDocument: string;
    fingerprintCollected: boolean;
    signedMode: SignedMode;
    signature: string;
  }

  const draftInitial: CfoDraft = useMemo(
    () => ({
      mode: "COMPLETE",
      blocks: {},
      inventory: { estado_denticao: "", restauracoes: "", protese: "", aparelho: "", observacoes: "" },
      presentes: "",
      ausentes: "",
      dentistId: session.user?.dentist_id ?? "",
      bloodPressure: "",
      chiefComplaint: "",
      observations: "",
      prefilledByPatient: false,
      accepted: false,
      declarationText: ANAMNESIS_DECLARATION_DEFAULT_TEXT,
      place: "",
      signerType: "PATIENT",
      signerName: patient.nome_completo,
      signerDocument: patient.cpf ?? "",
      responsibleName: "",
      responsibleDocument: "",
      witnessName: "",
      witnessDocument: "",
      fingerprintCollected: false,
      signedMode: "NONE",
      signature: "",
    }),
    [patient.nome_completo, patient.cpf, session.user?.dentist_id],
  );

  const draftValue: CfoDraft = {
    mode,
    blocks,
    inventory,
    presentes,
    ausentes,
    dentistId,
    bloodPressure,
    chiefComplaint,
    observations,
    prefilledByPatient,
    accepted,
    declarationText,
    place,
    signerType,
    signerName,
    signerDocument,
    responsibleName,
    responsibleDocument,
    witnessName,
    witnessDocument,
    fingerprintCollected,
    signedMode,
    signature,
  };

  const draft = useDraftSnapshot<CfoDraft>(
    `anamnese-cfo:${patient.id}`,
    draftInitial,
    draftValue,
    (d) => {
      hadDraftRef.current = true;
      setMode(d.mode ?? "COMPLETE");
      setBlocks(d.blocks ?? {});
      setInventory({ ...draftInitial.inventory, ...(d.inventory ?? {}) });
      setPresentes(d.presentes ?? "");
      setAusentes(d.ausentes ?? "");
      setDentistId(d.dentistId ?? "");
      setBloodPressure(d.bloodPressure ?? "");
      setChiefComplaint(d.chiefComplaint ?? "");
      setObservations(d.observations ?? "");
      setPrefilledByPatient(Boolean(d.prefilledByPatient));
      setAccepted(Boolean(d.accepted));
      setDeclarationText(d.declarationText ?? ANAMNESIS_DECLARATION_DEFAULT_TEXT);
      setPlace(d.place ?? "");
      setSignerType(d.signerType ?? "PATIENT");
      setSignerName(d.signerName ?? "");
      setSignerDocument(d.signerDocument ?? "");
      setResponsibleName(d.responsibleName ?? "");
      setResponsibleDocument(d.responsibleDocument ?? "");
      setWitnessName(d.witnessName ?? "");
      setWitnessDocument(d.witnessDocument ?? "");
      setFingerprintCollected(Boolean(d.fingerprintCollected));
      setSignedMode(d.signedMode ?? "NONE");
      setSignature(d.signature ?? "");
    },
    "anamnese CFO",
  );

  const loadPolicy = useCallback(async () => {
    try {
      const res = await api.patientRetention(patient.id);
      setRetention(res);
      setRetentionError(null);
      if (hadDraftRef.current) return;
      const cap = res.signature_policy.capacity;
      if (cap === "UNDER_16") {
        setSignerType("RESPONSIBLE");
        setSignerName("");
        setSignerDocument("");
      } else if (cap === "BETWEEN_16_18") {
        setSignerType("PATIENT_RESPONSIBLE");
        setSignerName(patient.nome_completo);
        setSignerDocument(patient.cpf ?? "");
      } else {
        setSignerType("PATIENT");
        setSignerName(patient.nome_completo);
        setSignerDocument(patient.cpf ?? "");
      }
    } catch (err) {
      setRetentionError(errorMessage(err));
    }
  }, [patient.id, patient.nome_completo, patient.cpf]);

  useEffect(() => {
    void loadPolicy();
  }, [loadPolicy]);

  const capacity = retention?.signature_policy.capacity ?? "UNKNOWN";
  const policyWarning = retention?.signature_policy.warning ?? "";

  // Sugere o signatário conforme a capacidade, sem impedir o backend de validar.
  const allowedSignerTypes = useMemo(() => {
    if (capacity === "UNDER_16") return SIGNER_TYPE_OPTIONS.filter((s) => s.id === "RESPONSIBLE");
    if (capacity === "BETWEEN_16_18") return SIGNER_TYPE_OPTIONS.filter((s) => s.id === "PATIENT_RESPONSIBLE");
    if (capacity === "ADULT") return SIGNER_TYPE_OPTIONS.filter((s) => s.id === "PATIENT" || s.id === "A_ROGO");
    return SIGNER_TYPE_OPTIONS;
  }, [capacity]);

  const needsResponsible = signerType === "RESPONSIBLE" || signerType === "PATIENT_RESPONSIBLE";
  const isArogo = signerType === "A_ROGO";

  const setBlock = (key: string, value: string) => {
    setBlocks((prev) => ({ ...prev, [key]: value }));
    setFormError(null);
  };

  const handleSave = async () => {
    if (saving) return;
    setFormError(null);

    const bpIssue = bloodPressureError(bloodPressure);
    if (bpIssue) {
      setFormError(bpIssue);
      return;
    }
    const effectiveComplaint = (chiefComplaint.trim() || blocks.queixa_principal || "").trim();
    if (!effectiveComplaint) {
      setFormError("Informe a queixa principal (campo próprio ou bloco Queixa principal).");
      return;
    }
    const invalidPresent = presentes
      .split(/[\s,;]+/)
      .map((p) => p.trim())
      .filter((p) => p.length > 0 && !isValidToothCode(p));
    const invalidAbsent = ausentes
      .split(/[\s,;]+/)
      .map((p) => p.trim())
      .filter((p) => p.length > 0 && !isValidToothCode(p));
    if (invalidPresent.length > 0 || invalidAbsent.length > 0) {
      setFormError(
        `Código(s) FDI inválido(s): ${[...invalidPresent, ...invalidAbsent].join(", ")}. Use dois dígitos (ex.: 11, 26, 55).`,
      );
      return;
    }
    if (signedMode !== "NONE" && !accepted) {
      setFormError("A declaração de veracidade das informações deve ser aceita antes da assinatura.");
      return;
    }
    if (signedMode === "SCREEN" && !signature.startsWith("data:image/png;base64,")) {
      setFormError("Desenhe a assinatura na tela ou altere a forma de assinatura.");
      return;
    }
    if (signedMode !== "NONE") {
      if (capacity === "UNDER_16" && signerType !== "RESPONSIBLE") {
        setFormError("Paciente menor de 16 anos: a assinatura deve ser exclusivamente do Responsável Legal.");
        return;
      }
      if (capacity === "BETWEEN_16_18" && signerType !== "PATIENT_RESPONSIBLE") {
        setFormError("Paciente entre 16 e 18 anos: assinatura do paciente + Responsável Legal.");
        return;
      }
      if (needsResponsible && !responsibleName.trim()) {
        setFormError("Informe o nome do Responsável Legal.");
        return;
      }
      if (isArogo) {
        if (!signerName.trim()) {
          setFormError("Informe o nome do signatário a rogo.");
          return;
        }
        if (!witnessName.trim() || !witnessDocument.trim()) {
          setFormError("Assinatura a rogo exige testemunha com nome e documento.");
          return;
        }
        if (!fingerprintCollected) {
          setFormError("Assinatura a rogo exige a impressão digital do paciente (além da testemunha).");
          return;
        }
      }
    } else if (!signerName.trim() && signerType !== "RESPONSIBLE") {
      // rascunho sem assinatura: nome do signatário pode ficar vazio
    }

    const cleanBlocks: Record<string, string> = {};
    for (const b of ANAMNESIS_CFO_BLOCKS) {
      const v = (blocks[b.key] ?? "").trim();
      if (v) cleanBlocks[b.key] = v;
    }
    if (effectiveComplaint && !cleanBlocks.queixa_principal) {
      cleanBlocks.queixa_principal = effectiveComplaint;
    }

    setSaving(true);
    try {
      const saved = await api.anamnesisSaveCfo({
        patient_id: patient.id,
        dentist_id: dentistId || null,
        mode,
        blocks: cleanBlocks,
        inventory: {
          estado_denticao: inventory.estado_denticao.trim(),
          dentes_presentes: splitTeeth(presentes),
          dentes_ausentes: splitTeeth(ausentes),
          restauracoes: inventory.restauracoes.trim(),
          protese: inventory.protese.trim(),
          aparelho: inventory.aparelho.trim(),
          observacoes: inventory.observacoes.trim(),
        },
        declaration: {
          accepted,
          text: declarationText.trim(),
          place: place.trim(),
          signer_type: signerType,
          signer_name: signerName.trim(),
          signer_document: signerDocument.trim(),
          responsible_name: responsibleName.trim(),
          responsible_document: responsibleDocument.trim(),
          witness_name: witnessName.trim(),
          witness_document: witnessDocument.trim(),
          fingerprint_collected: fingerprintCollected,
        },
        blood_pressure: bloodPressure.trim(),
        chief_complaint: effectiveComplaint,
        observations: observations.trim(),
        signed_mode: signedMode,
        signature_data: signedMode === "SCREEN" ? signature : "",
        signer_type: signerType,
        signer_name: signerName.trim(),
        signer_document: signerDocument.trim(),
        prefilled_by_patient: prefilledByPatient,
      });
      toast.success(
        saved.signed_mode === "NONE" ? "Anamnese CFO registrada como rascunho." : "Anamnese CFO registrada e assinada.",
      );
      draft.clearDraft();
      onSaved(saved);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="mt-4 rounded-2xl border border-primary/25 bg-primary-50/30 p-4">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-2">
        <div>
          <h4 className="text-[14px] font-semibold text-ink">Nova anamnese padrão CFO</h4>
          <p className="text-[12px] text-muted">
            17 blocos estruturados, inventário odontológico, declaração de veracidade e assinatura conforme capacidade civil.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone="accent">Manual CFO 2026</Badge>
        </div>
      </div>

      <DraftBanner
        restored={draft.restored}
        onDiscard={draft.discardDraft}
        label="Rascunho da anamnese CFO recuperado"
        description="Os dados preenchidos foram preservados após bloqueio ou saída da tela. Revise antes de registrar."
        className="mb-3"
      />

      <div className="space-y-5">
        <div className="grid gap-3 sm:grid-cols-3">
          <Field label="Modalidade" htmlFor="anam-cfo-mode">
            <Select id="anam-cfo-mode" value={mode} onChange={(e) => setMode(e.target.value)} disabled={saving}>
              {ANAMNESIS_CFO_MODES.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Dentista responsável" htmlFor="anam-cfo-dentista">
            <Select id="anam-cfo-dentista" value={dentistId} onChange={(e) => setDentistId(e.target.value)} disabled={saving}>
              <option value="">Não informar</option>
              {dentists.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.nome}
                </option>
              ))}
            </Select>
          </Field>
          <Field
            label="Pressão arterial (opcional)"
            htmlFor="anam-cfo-pa"
            hint="Formato sistólica/diastólica, por exemplo 120/80 mmHg."
            error={formError ? (bloodPressureError(bloodPressure) ?? undefined) : undefined}
          >
            <Input
              id="anam-cfo-pa"
              value={bloodPressure}
              onChange={(e) => {
                setBloodPressure(e.target.value);
                setFormError(null);
              }}
              placeholder="Ex.: 120/80 mmHg"
              maxLength={20}
              disabled={saving}
              invalid={formError !== null && bloodPressureError(bloodPressure) !== null}
            />
          </Field>
        </div>

        <div>
          <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Identificação da consulta</h5>
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Queixa principal (obrigatória)" htmlFor="anam-cfo-queixa">
              <Input
                id="anam-cfo-queixa"
                value={chiefComplaint}
                onChange={(e) => setChiefComplaint(e.target.value)}
                placeholder="Motivo principal da consulta"
                maxLength={500}
                disabled={saving}
              />
            </Field>
            <Field label="Observações do profissional" htmlFor="anam-cfo-obs">
              <Input
                id="anam-cfo-obs"
                value={observations}
                onChange={(e) => setObservations(e.target.value)}
                placeholder="Observações clínicas complementares"
                maxLength={2000}
                disabled={saving}
              />
            </Field>
          </div>
        </div>

        <div>
          <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Blocos da anamnese (17)</h5>
          <div className="grid gap-3 sm:grid-cols-2">
            {ANAMNESIS_CFO_BLOCKS.map((b, idx) => (
              <Field
                key={b.key}
                label={`${idx + 1}. ${b.label}`}
                htmlFor={`anam-cfo-${b.key}`}
                className={b.key === "declaracao" ? "sm:col-span-2" : undefined}
              >
                <Textarea
                  id={`anam-cfo-${b.key}`}
                  rows={b.key === "declaracao" ? 2 : 2}
                  value={blocks[b.key] ?? ""}
                  onChange={(e) => setBlock(b.key, e.target.value)}
                  placeholder={b.placeholder}
                  maxLength={4000}
                  disabled={saving}
                />
              </Field>
            ))}
          </div>
        </div>

        <div>
          <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Inventário odontológico</h5>
          <div className="grid gap-3 sm:grid-cols-2">
            {ANAMNESIS_INVENTORY_TEXT_FIELDS.map((f) => (
              <Field key={f.key} label={f.label} htmlFor={`anam-inv-${f.key}`} className={f.rows ? "sm:col-span-2" : undefined}>
                <Textarea
                  id={`anam-inv-${f.key}`}
                  rows={f.rows ?? 2}
                  value={inventory[f.key] ?? ""}
                  onChange={(e) => setInventory((prev) => ({ ...prev, [f.key]: e.target.value }))}
                  placeholder={f.placeholder}
                  maxLength={2000}
                  disabled={saving}
                />
              </Field>
            ))}
            <Field label="Dentes presentes (códigos FDI)" htmlFor="anam-inv-presentes" hint="Separe por vírgula ou espaço. Ex.: 11, 12, 13, 21, 22, 23.">
              <Input
                id="anam-inv-presentes"
                value={presentes}
                onChange={(e) => setPresentes(e.target.value)}
                placeholder="11, 12, 13..."
                disabled={saving}
              />
            </Field>
            <Field label="Dentes ausentes (códigos FDI)" htmlFor="anam-inv-ausentes" hint="Separe por vírgula ou espaço. Ex.: 18, 28, 38, 48.">
              <Input
                id="anam-inv-ausentes"
                value={ausentes}
                onChange={(e) => setAusentes(e.target.value)}
                placeholder="18, 28, 38..."
                disabled={saving}
              />
            </Field>
          </div>
        </div>

        <div>
          <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Declaração de veracidade</h5>
          {retentionError ? (
            <Callout tone="warning" className="mb-3" title="Não foi possível verificar a capacidade civil">
              {retentionError}. O backend validará a política de assinatura ao salvar.
            </Callout>
          ) : (
            <Callout tone="primary" className="mb-3" title="Capacidade civil e assinatura">
              <strong>{patient.nome_completo}</strong>
              {retention ? ` — ${capacityLabel(retention.signature_policy.capacity)} (${retention.age_years ?? "?"} ano(s))` : ""}.
              {policyWarning ? ` ${policyWarning}` : ""}
            </Callout>
          )}
          <div className="space-y-3">
            <div className="rounded-xl border border-border bg-surface p-3">
              <Checkbox
                checked={accepted}
                onChange={setAccepted}
                disabled={saving}
                label={<span className="font-medium text-ink">A declaração de veracidade foi lida e aceita pelo paciente/responsável</span>}
              />
              <Textarea
                className="mt-2"
                rows={2}
                value={declarationText}
                onChange={(e) => setDeclarationText(e.target.value)}
                placeholder="Texto da declaração"
                maxLength={2000}
                aria-label="Texto da declaração de veracidade"
                disabled={saving}
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Local" htmlFor="anam-decl-place">
                <Input id="anam-decl-place" value={place} onChange={(e) => setPlace(e.target.value)} placeholder="Cidade/UF" maxLength={120} disabled={saving} />
              </Field>
              <Field label="Quem assina (capacidade civil)" htmlFor="anam-decl-signer-type">
                <Select id="anam-decl-signer-type" value={signerType} onChange={(e) => setSignerType(e.target.value)} disabled={saving}>
                  {allowedSignerTypes.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={isArogo ? "Nome do signatário a rogo" : needsResponsible && signerType === "RESPONSIBLE" ? "Nome do Responsável Legal" : "Nome do paciente/signatário"} htmlFor="anam-decl-signer-name">
                <Input id="anam-decl-signer-name" value={signerName} onChange={(e) => setSignerName(e.target.value)} maxLength={160} disabled={saving} />
              </Field>
              <Field label="Documento do signatário (CPF/RG)" htmlFor="anam-decl-signer-doc">
                <Input id="anam-decl-signer-doc" value={signerDocument} onChange={(e) => setSignerDocument(e.target.value)} maxLength={40} disabled={saving} />
              </Field>
              {needsResponsible ? (
                <>
                  <Field label="Nome do Responsável Legal (obrigatório)" htmlFor="anam-decl-resp-name">
                    <Input id="anam-decl-resp-name" value={responsibleName} onChange={(e) => setResponsibleName(e.target.value)} maxLength={160} disabled={saving} />
                  </Field>
                  <Field label="Documento do Responsável Legal" htmlFor="anam-decl-resp-doc">
                    <Input id="anam-decl-resp-doc" value={responsibleDocument} onChange={(e) => setResponsibleDocument(e.target.value)} maxLength={40} disabled={saving} />
                  </Field>
                </>
              ) : null}
            </div>

            {isArogo ? (
              <div className="rounded-2xl border border-warning-border bg-warning-50/40 p-3">
                <p className="mb-2 flex items-start gap-1.5 text-[12px] font-medium text-warning">
                  <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                  Assinatura a rogo: exige impressão digital do paciente e testemunha. A testemunha sozinha não substitui a
                  manifestação do paciente.
                </p>
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field label="Nome da testemunha (obrigatório)" htmlFor="anam-decl-witness">
                    <Input id="anam-decl-witness" value={witnessName} onChange={(e) => setWitnessName(e.target.value)} maxLength={160} disabled={saving} />
                  </Field>
                  <Field label="Documento da testemunha (obrigatório)" htmlFor="anam-decl-witness-doc">
                    <Input id="anam-decl-witness-doc" value={witnessDocument} onChange={(e) => setWitnessDocument(e.target.value)} maxLength={40} disabled={saving} />
                  </Field>
                </div>
                <div className="mt-3">
                  <Switch
                    checked={fingerprintCollected}
                    onChange={setFingerprintCollected}
                    disabled={saving}
                    label="Impressão digital do paciente colhida"
                    description="Obrigatória na assinatura a rogo."
                  />
                </div>
              </div>
            ) : null}

            <div className="rounded-xl border border-border bg-surface p-3">
              <Switch
                checked={prefilledByPatient}
                onChange={setPrefilledByPatient}
                disabled={saving}
                label="Formulário pré-preenchido pelo paciente"
                description="Marque quando o paciente respondeu ao questionário antes da consulta."
              />
            </div>
          </div>
        </div>

        <div>
          <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">
            <FileSignature className="mr-1 inline size-3.5" aria-hidden="true" />
            Assinatura da anamnese
          </h5>
          <SegmentedControl
            options={SIGNED_MODE_OPTIONS}
            value={signedMode}
            onChange={(v) => {
              setSignedMode(v as SignedMode);
              if (v !== "SCREEN") setSignature("");
              setFormError(null);
            }}
            ariaLabel="Forma de assinatura da anamnese CFO"
          />
          {signedMode === "SCREEN" ? (
            <div className="mt-3 max-w-xl">
              <SignaturePad value={signature} onChange={setSignature} disabled={saving} />
            </div>
          ) : (
            <p className="mt-2 flex items-start gap-1.5 text-[12px] text-muted">
              <ShieldAlert className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
              {signedMode === "PAPER"
                ? "A forma de assinatura será registrada como papel; a via física assinada deve ser arquivada no prontuário."
                : "Rascunho: a anamnese será salva sem data de assinatura. Para assinar depois, registre uma nova versão."}
            </p>
          )}
        </div>

        {formError ? (
          <Callout tone="danger" title="Não foi possível salvar a anamnese CFO">
            {formError}
          </Callout>
        ) : null}

        <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border pt-3">
          <Button variant="secondary" onClick={onCancel} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void handleSave()} loading={saving}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            Registrar anamnese CFO
          </Button>
        </div>
      </div>
    </div>
  );
}
