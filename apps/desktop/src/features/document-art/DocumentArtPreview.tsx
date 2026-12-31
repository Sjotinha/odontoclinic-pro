import type { CSSProperties, ReactNode } from "react";
import { demoBody, previewLegalBase, type PreviewDoc } from "./documentArt";

const A4 = { w: 794, h: 1123, pad: "34px 48px 26px", watermark: 310 };
const A5 = { w: 559, h: 794, pad: "24px 32px 18px", watermark: 220 };

function initials(name: string): string {
  return (
    name
      .trim()
      .split(/\s+/)
      .filter((p) => p.length > 2 && !["de", "da", "do", "das", "dos", "e"].includes(p.toLowerCase()))
      .slice(0, 2)
      .map((p) => p[0]?.toUpperCase() ?? "")
      .join("") || "OC"
  );
}

/** Emblema odontológico vetorial (viewBox 0 0 80 80). */
export function DentalEmblem({ size, color }: { size: number; color: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 80 80" aria-hidden="true" style={{ display: "block" }}>
      <path
        d="M40 12c-7-7-17-9-25-4-9 6-11 19-7 31 3 9 8 17 12 23 3 4 8 3 9-2 2-7 4-13 11-13s9 6 11 13c1 5 6 6 9 2 4-6 9-14 12-23 4-12 2-25-7-31-8-5-18-3-25 4z"
        fill="none"
        stroke={color}
        strokeWidth="2.6"
        strokeLinejoin="round"
      />
      <path
        d="M25 30c4-8 12-11 15-6 3-5 11-2 15 6"
        fill="none"
        stroke={color}
        strokeWidth="2"
        strokeLinecap="round"
        opacity="0.65"
      />
      <circle cx="40" cy="47" r="4" fill={color} opacity="0.35" />
    </svg>
  );
}

function Watermark({
  doc,
  size,
  watermarkUrl,
}: {
  doc: PreviewDoc;
  size: number;
  watermarkUrl: string | null;
}) {
  if (!doc.theme.watermark.show) return null;
  const opacity = doc.theme.watermark.opacity;
  const useLogo = doc.theme.watermark.style === "LOGO" && !!watermarkUrl;
  return (
    <div
      aria-hidden="true"
      style={{
        position: "absolute",
        left: "50%",
        top: "50%",
        width: size,
        height: size,
        transform: "translate(-50%, -50%)",
        opacity,
        pointerEvents: "none",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {useLogo ? (
        <img
          src={watermarkUrl ?? ""}
          alt=""
          style={{ maxWidth: "100%", maxHeight: "100%", objectFit: "contain", filter: "grayscale(1)" }}
        />
      ) : (
        <DentalEmblem size={size} color={doc.theme.colors.primary} />
      )}
    </div>
  );
}

function DecorativeCurves({ doc }: { doc: PreviewDoc }) {
  if (!doc.theme.header.curves) return null;
  const { primary, primary_light, secondary } = doc.theme.colors;
  return (
    <>
      <svg
        viewBox="0 0 280 190"
        aria-hidden="true"
        style={{ position: "absolute", top: 0, right: 0, width: 280, height: 190, pointerEvents: "none" }}
      >
        <path
          d="M70 0C120 62 190 84 280 64V0Z"
          fill={primary}
          opacity="0.085"
        />
        <path
          d="M132 0C176 42 224 56 280 52V0Z"
          fill={primary_light}
          opacity="0.11"
        />
        <path d="M196 0C222 20 250 30 280 34" fill="none" stroke={secondary} strokeWidth="1.4" opacity="0.7" />
      </svg>
      <svg
        viewBox="0 0 220 130"
        aria-hidden="true"
        style={{ position: "absolute", bottom: 0, left: 0, width: 220, height: 130, pointerEvents: "none" }}
      >
        <path d="M0 44C54 56 122 92 152 130H0Z" fill={primary} opacity="0.07" />
        <path d="M0 78C40 82 76 102 96 130H0Z" fill={secondary} opacity="0.16" />
      </svg>
    </>
  );
}

function Divider({ doc }: { doc: PreviewDoc }) {
  if (!doc.theme.header.divider) return null;
  const { border, secondary } = doc.theme.colors;
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 8, margin: "8px 0 10px" }} aria-hidden="true">
      <span style={{ flex: 1, height: 1, background: border }} />
      <span
        style={{
          width: 6,
          height: 6,
          transform: "rotate(45deg)",
          background: secondary,
          display: "inline-block",
        }}
      />
      <span style={{ flex: 1, height: 1, background: border }} />
    </div>
  );
}

function LogoOrFallback({ doc, logoUrl }: { doc: PreviewDoc; logoUrl: string | null }) {
  const h = doc.theme.header;
  if (!h.show_logo) return null;
  const { primary, border, tint } = doc.theme.colors;
  const height = Math.max(32, Math.min(96, h.logo_height_px || 56));
  const frameStyle: CSSProperties = {};
  if (h.logo_frame === "CIRCLE") {
    frameStyle.borderRadius = "50%";
    frameStyle.background = tint;
    frameStyle.border = `1px solid ${border}`;
    frameStyle.padding = Math.max(4, height * 0.12);
  } else if (h.logo_frame === "ROUNDED") {
    frameStyle.borderRadius = 12;
    frameStyle.background = tint;
    frameStyle.padding = Math.max(4, height * 0.1);
  } else if (h.logo_frame === "THIN_BORDER") {
    frameStyle.borderRadius = 4;
    frameStyle.border = `1px solid ${border}`;
    frameStyle.padding = 4;
  }
  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        height,
        minWidth: h.logo_frame === "CIRCLE" ? height : undefined,
        flexShrink: 0,
        ...frameStyle,
      }}
    >
      {logoUrl ? (
        <img
          src={logoUrl}
          alt="Logo da clínica"
          style={{ height: "100%", width: "auto", maxWidth: 220, objectFit: "contain", display: "block" }}
        />
      ) : h.fallback === "MONOGRAM" ? (
        <span
          style={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            width: height - 8,
            height: height - 8,
            borderRadius: "50%",
            background: primary,
            color: "#FFFFFF",
            fontWeight: 700,
            fontSize: Math.max(12, (height - 8) * 0.34),
            letterSpacing: 0.5,
            fontFamily: "'Segoe UI', Helvetica, Arial, sans-serif",
          }}
        >
          {initials(doc.theme.name ? doc.theme.name : "Clínica Odontologia")}
        </span>
      ) : (
        <DentalEmblem size={height} color={primary} />
      )}
    </div>
  );
}

function PatientCard({ doc }: { doc: PreviewDoc }) {
  const { tint, primary, border, ink, muted } = doc.theme.colors;
  const lines = [
    "Maria Clara de Almeida",
    "CPF: 529.982.247-25 · RG: 12.345.678-9 · Nascimento: 12/04/1988",
    "Av. Paulista, 1000, Sala 42 — Bela Vista — São Paulo/SP — CEP 01310-100",
  ];
  if (!doc.theme.patient_card) {
    return (
      <div style={{ fontSize: "0.86em", color: ink, marginBottom: 10 }}>
        {lines.map((l, i) => (
          <div key={i} style={{ fontWeight: i === 0 ? 600 : 400, color: i === 0 ? ink : muted }}>
            {l}
          </div>
        ))}
      </div>
    );
  }
  return (
    <div
      style={{
        background: tint,
        borderLeft: `3.5px solid ${primary}`,
        borderTop: `1px solid ${border}`,
        borderRight: `1px solid ${border}`,
        borderBottom: `1px solid ${border}`,
        borderRadius: 3,
        padding: "7px 10px",
        marginBottom: 10,
        fontFamily: doc.theme.font_family === "SANS" ? "'Segoe UI', Helvetica, Arial, sans-serif" : "Georgia, 'Times New Roman', serif",
      }}
    >
      <div style={{ fontSize: "0.68em", letterSpacing: 0.8, textTransform: "uppercase", color: primary, fontWeight: 700 }}>
        Paciente
      </div>
      {lines.map((l, i) => (
        <div
          key={i}
          style={{
            fontSize: i === 0 ? "0.98em" : "0.8em",
            fontWeight: i === 0 ? 700 : 400,
            color: i === 0 ? ink : muted,
            lineHeight: 1.4,
            marginTop: i === 0 ? 2 : 0,
          }}
        >
          {l}
        </div>
      ))}
    </div>
  );
}

function PreviewPage({
  doc,
  logoUrl,
  watermarkUrl,
  pageNumber,
  totalPages,
  variant,
  viaIndex,
  clinicName,
}: {
  doc: PreviewDoc;
  logoUrl: string | null;
  watermarkUrl: string | null;
  pageNumber: number;
  totalPages: number;
  variant: "A4" | "A5";
  viaIndex: number | null | undefined;
  clinicName: string;
}) {
  const dims = variant === "A4" ? A4 : A5;
  const c = doc.theme.colors;
  const th = doc.theme;
  const isSans = th.font_family === "SANS";
  const fontFamily = isSans
    ? "'Segoe UI', Helvetica, Arial, sans-serif"
    : "Georgia, 'Times New Roman', serif";
  const basePx = th.base_font_size * 1.3333;
  const compactHeader = pageNumber > 1 && th.continuation !== "FULL";
  const footerOnly = pageNumber > 1 && th.continuation === "FOOTER_ONLY";
  const h = th.header;
  const justify = h.logo_align === "CENTER" ? "center" : h.logo_align === "RIGHT" ? "flex-end" : "flex-start";
  const sections = demoBody(doc.docType);
  const contactLines = [
    "Av. Paulista, 1000, Sala 42 — Bela Vista — São Paulo/SP",
    "Tel./WhatsApp: (11) 3000-0000 · contato@clinicasorriso.com.br",
  ];
  const issuerLines = [
    "CNPJ/CPF: 12.345.678/0001-90",
    "Responsável Técnico: Dra. Ana Beatriz Souza (CRO-SP 12345)",
    "EPAO: EPAO-SP 12345",
  ];

  const viaLabel = totalPages > 1 || viaIndex != null ? doc.viaLabels[(viaIndex ?? pageNumber - 1) % Math.max(1, doc.viaLabels.length)] : null;

  return (
    <div
      style={{
        position: "relative",
        width: dims.w,
        height: dims.h,
        background: "#FFFFFF",
        color: c.ink,
        fontFamily,
        fontSize: basePx,
        lineHeight: 1.42,
        overflow: "hidden",
        boxShadow: "0 12px 32px rgba(15, 23, 42, 0.22), 0 1px 2px rgba(15, 23, 42, 0.12)",
        borderRadius: 2,
        boxSizing: "border-box",
        colorScheme: "light",
      }}
      data-art-paper="true"
    >
      {th.header.top_bar ? (
        <div
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            top: 0,
            height: 6,
            background: `linear-gradient(90deg, ${c.primary}, ${c.primary_light})`,
          }}
        />
      ) : null}
      {th.header.frame ? (
        <div
          style={{
            position: "absolute",
            inset: 14,
            border: `1px solid ${c.border}`,
            borderRadius: 4,
            pointerEvents: "none",
          }}
        />
      ) : null}
      <DecorativeCurves doc={doc} />
      <Watermark doc={doc} size={dims.watermark} watermarkUrl={watermarkUrl} />

      <div
        style={{
          position: "relative",
          zIndex: 2,
          height: "100%",
          padding: dims.pad,
          display: "flex",
          flexDirection: "column",
          boxSizing: "border-box",
        }}
      >
        {footerOnly ? (
          <div style={{ flex: 1 }} />
        ) : compactHeader ? (
          <div style={{ marginBottom: 12 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
              <span style={{ fontWeight: 700, color: c.primary, fontSize: "1.02em" }}>{clinicName}</span>
              {doc.seal ? (
                <span
                  style={{
                    border: `1px solid ${c.secondary}`,
                    color: c.primary,
                    borderRadius: 999,
                    padding: "2px 9px",
                    fontSize: "0.66em",
                    letterSpacing: 0.7,
                    textTransform: "uppercase",
                    fontWeight: 700,
                  }}
                >
                  {doc.seal}
                </span>
              ) : null}
            </div>
            <Divider doc={doc} />
          </div>
        ) : (
          <div style={{ marginBottom: 4 }}>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: justify,
                gap: 14,
                flexWrap: justify === "center" ? "wrap" : "nowrap",
                minHeight: h.show_logo ? 44 : 0,
              }}
            >
              <LogoOrFallback doc={doc} logoUrl={logoUrl} />
              <div style={{ minWidth: 0, flex: justify === "center" ? "0 1 auto" : 1, textAlign: justify === "flex-end" ? "right" : "left" }}>
                <div
                  style={{
                    fontSize: "1.34em",
                    fontWeight: 700,
                    color: c.primary,
                    lineHeight: 1.15,
                    letterSpacing: 0.2,
                  }}
                >
                  {clinicName}
                </div>
                <div style={{ fontSize: "0.72em", color: c.muted, marginTop: 2 }}>
                  {isSans ? "Odontologia • Excelência no cuidado" : "Odontologia • Cuidado e excelência"}
                </div>
                <div style={{ fontSize: "0.64em", color: c.muted, marginTop: 3, lineHeight: 1.4 }}>
                  {issuerLines.map((l) => (
                    <div key={l}>{l}</div>
                  ))}
                </div>
                {doc.headerText ? (
                  <div style={{ fontSize: "0.7em", color: c.ink, marginTop: 3 }}>{doc.headerText}</div>
                ) : null}
              </div>
              {h.contact_in_header ? (
                <div style={{ fontSize: "0.62em", color: c.muted, textAlign: justify === "flex-end" ? "left" : "right", lineHeight: 1.45, maxWidth: 190 }}>
                  {contactLines.map((l) => (
                    <div key={l}>{l}</div>
                  ))}
                </div>
              ) : null}
            </div>
            {h.contact_in_header && doc.headerText ? null : null}
            {doc.seal && !h.contact_in_header && justify !== "center" ? (
              <div style={{ display: "flex", justifyContent: "flex-end", marginTop: -18 }}>
                <span
                  style={{
                    border: `1px solid ${c.secondary}`,
                    color: c.primary,
                    borderRadius: 999,
                    padding: "2px 10px",
                    fontSize: "0.66em",
                    letterSpacing: 0.7,
                    textTransform: "uppercase",
                    fontWeight: 700,
                  }}
                >
                  {doc.seal}
                </span>
              </div>
            ) : null}
            <Divider doc={doc} />
          </div>
        )}

        <div style={{ flex: 1, minHeight: 0, overflow: "hidden" }}>
          {viaLabel ? (
            <div
              style={{
                display: "inline-block",
                background: doc.blueLocked ? c.tint : c.tint,
                border: `1px solid ${c.border}`,
                color: c.primary,
                borderRadius: 3,
                padding: "2px 8px",
                fontSize: "0.72em",
                fontWeight: 700,
                letterSpacing: 0.4,
                marginBottom: 6,
              }}
            >
              {viaLabel}
            </div>
          ) : null}
          <h1
            style={{
              margin: "2px 0 10px",
              textAlign: "center",
              fontSize: "1.42em",
              lineHeight: 1.25,
              color: c.primary,
              fontWeight: 700,
              letterSpacing: 0.2,
            }}
          >
            {doc.title}
          </h1>
          {doc.introText ? (
            <p style={{ margin: "0 0 8px", color: c.ink, fontSize: "0.95em" }}>{doc.introText}</p>
          ) : null}
          {pageNumber === 1 ? <PatientCard doc={doc} /> : null}
          {doc.docType === "NOTIFICACAO_B" || doc.docType === "RECEITA_CONTROLE_ESPECIAL" ? (
            <div
              style={{
                background: c.tint,
                border: `1px solid ${c.border}`,
                borderLeft: `3.5px solid ${c.primary}`,
                padding: "6px 9px",
                marginBottom: 9,
                fontSize: "0.8em",
                color: c.ink,
              }}
            >
              <strong style={{ color: c.primary }}>
                {doc.docType === "NOTIFICACAO_B" ? "NOTIFICAÇÃO DE RECEITA B" : "RECEITUÁRIO DE CONTROLE ESPECIAL"}
              </strong>
              <div>Medicamento sujeito a controle especial. Apresentar documento de identidade. Válido em todo território nacional.</div>
            </div>
          ) : null}
          {sections.map((sec, idx) => (
            <div key={idx} style={{ marginBottom: 7 }}>
              {sec.heading ? (
                <div style={{ fontWeight: 700, color: c.primary, fontSize: "0.98em", margin: "6px 0 3px" }}>{sec.heading}</div>
              ) : null}
              {sec.paragraphs.map((p, i) => (
                <p key={i} style={{ margin: "0 0 4px", color: c.ink, fontSize: "0.93em", textAlign: "justify" }}>
                  {p}
                </p>
              ))}
              {sec.bullets ? (
                <div style={{ fontSize: "0.9em", color: c.ink }}>
                  {sec.bullets.map((b, i) => (
                    <div
                      key={i}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 8,
                        padding: "3px 6px",
                        background: i % 2 === 0 ? c.tint : "transparent",
                        borderBottom: `1px solid ${c.border}`,
                      }}
                    >
                      <span>{b}</span>
                    </div>
                  ))}
                </div>
              ) : null}
            </div>
          ))}
          {doc.docType === "ORCAMENTO_PLANO" ? (
            <div style={{ display: "flex", gap: 8, marginTop: 6 }}>
              {["16", "17", "26"].map((tooth) => (
                <div
                  key={tooth}
                  style={{
                    width: 52,
                    height: 52,
                    borderRadius: 6,
                    background: c.tint,
                    border: `1px solid ${c.border}`,
                    display: "flex",
                    flexDirection: "column",
                    alignItems: "center",
                    justifyContent: "center",
                    gap: 2,
                    color: c.primary,
                  }}
                >
                  <DentalEmblem size={22} color={c.primary} />
                  <span style={{ fontSize: "0.68em", fontWeight: 700 }}>{tooth}</span>
                </div>
              ))}
            </div>
          ) : null}
          {doc.docType === "CONTRATO" && viaLabel ? (
            <div style={{ fontSize: "0.78em", color: c.muted, marginTop: 4 }}>
              As partes declaram ciência das cláusulas e assinam o presente instrumento em duas vias de igual teor.
            </div>
          ) : null}
          {doc.docType === "TCLE" ? (
            <div style={{ fontSize: "0.8em", color: c.muted, marginTop: 2 }}>
              Declaro que recebi as informações de forma clara e compreensível e autorizo a realização do procedimento indicado.
            </div>
          ) : null}
          {doc.closingText ? (
            <p style={{ margin: "6px 0 0", fontSize: "0.9em", color: c.ink }}>{doc.closingText}</p>
          ) : null}
          <div style={{ marginTop: 16, fontSize: "0.86em", color: c.ink }}>
            São Paulo, 31 de dezembro de 2026.
          </div>
          <div style={{ marginTop: 30, textAlign: "center", width: "64%", marginLeft: "auto", marginRight: "auto" }}>
            <div style={{ borderTop: `1px solid ${c.ink}`, paddingTop: 4, fontSize: "0.82em", fontWeight: 700, color: c.ink }}>
              Dra. Ana Beatriz Souza
            </div>
            <div style={{ fontSize: "0.72em", color: c.muted }}>Cirurgião-dentista · CRO-SP 12345</div>
          </div>
        </div>

        {doc.contractRubrics ? (
          <div style={{ display: "flex", justifyContent: "space-between", gap: 20, marginTop: 10 }}>
            {["Rubrica Contratante", "Rubrica Contratada"].map((label) => (
              <div key={label} style={{ width: 115, textAlign: "center" }}>
                <div style={{ borderTop: `1px solid ${c.muted}`, height: 18 }} />
                <div style={{ fontSize: "0.62em", color: c.muted, letterSpacing: 0.3 }}>{label}</div>
              </div>
            ))}
          </div>
        ) : null}

        {th.rubrica_text && doc.docType !== "CONTRATO" ? (
          <div style={{ fontSize: "0.62em", color: c.muted, textAlign: "right", marginTop: 4 }}>
            Rubrica: {th.rubrica_text}
          </div>
        ) : null}

        <div
          style={{
            marginTop: 8,
            borderTop: `1px solid ${c.border}`,
            paddingTop: 5,
            fontSize: "0.62em",
            color: c.muted,
            lineHeight: 1.45,
            position: "relative",
            zIndex: 3,
          }}
        >
          {doc.footerText ? <div style={{ fontStyle: "italic", color: c.ink }}>{doc.footerText}</div> : null}
          {doc.legalNotice ? <div style={{ color: c.primary, fontWeight: 600 }}>{doc.legalNotice}</div> : null}
          <div>{previewLegalBase(doc.docType)}</div>
          {th.footer.show_contact ? <div>{contactLines.join(" · ")}</div> : null}
          <div style={{ display: "flex", justifyContent: "space-between", gap: 10, marginTop: 2, alignItems: "center" }}>
            <span style={{ fontSize: "0.95em" }}>
              {th.footer.show_page_numbers ? `Página ${pageNumber} de ${totalPages}` : ""}
            </span>
            <span>
              {th.footer.show_document_id ? "ID do documento: EXEMPLO-ARTE-0001 · " : ""}
              OdontoClinic Pro
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}

function Scaled({ scale, width, height, children }: { scale: number; width: number; height: number; children: ReactNode }) {
  return (
    <div style={{ width: width * scale, height: height * scale, flexShrink: 0 }} data-art-scaled="true">
      <div style={{ width, height, transform: `scale(${scale})`, transformOrigin: "top left" }}>{children}</div>
    </div>
  );
}

/**
 * Prévia real da arte (A4/A5/A4 2 vias) com papel sempre branco, em tema claro ou escuro.
 * `page` é 1-based e representa a página/via exibida.
 */
export function DocumentArtPreview({
  doc,
  logoUrl,
  watermarkUrl,
  page,
  zoom,
  clinicName,
  onPageChange,
}: {
  doc: PreviewDoc;
  logoUrl: string | null;
  watermarkUrl: string | null;
  page: number;
  zoom: number;
  clinicName: string;
  onPageChange: (page: number) => void;
}) {
  const scale = zoom / 100;
  const totalPages = Math.max(1, doc.pages);

  if (doc.format === "A4_2UP") {
    // Duas páginas A5 lado a lado em uma folha A4; página única é duplicada nas duas colunas.
    const leftIdx = totalPages > 1 ? Math.min(page, totalPages) : 1;
    const rightIdx = totalPages > 1 ? (leftIdx === 1 ? 2 : 1) : 1;
    const gap = 18;
    const sheetW = A5.w * 2 + gap + 32;
    const sheetH = A5.h + 32;
    return (
      <div className="flex flex-col items-center gap-3">
        <div
          style={{
            background: "#E2E8F0",
            padding: 16,
            borderRadius: 6,
            boxShadow: "0 12px 32px rgba(15, 23, 42, 0.22)",
          }}
        >
          <Scaled scale={scale} width={sheetW - 32} height={sheetH - 32}>
            <div style={{ display: "flex", gap, width: sheetW - 32, height: sheetH - 32 }}>
              <button
                type="button"
                onClick={() => onPageChange(leftIdx)}
                title="Ver esta via em página inteira"
                style={{ border: 0, padding: 0, background: "transparent", cursor: "pointer", borderRadius: 2 }}
              >
                <PreviewPage
                  doc={doc}
                  logoUrl={logoUrl}
                  watermarkUrl={watermarkUrl}
                  pageNumber={leftIdx}
                  totalPages={totalPages}
                  variant="A5"
                  viaIndex={leftIdx - 1}
                  clinicName={clinicName}
                />
              </button>
              <button
                type="button"
                onClick={() => onPageChange(rightIdx)}
                title="Ver esta via em página inteira"
                style={{ border: 0, padding: 0, background: "transparent", cursor: "pointer", borderRadius: 2 }}
              >
                <PreviewPage
                  doc={doc}
                  logoUrl={logoUrl}
                  watermarkUrl={watermarkUrl}
                  pageNumber={rightIdx}
                  totalPages={totalPages}
                  variant="A5"
                  viaIndex={rightIdx - 1}
                  clinicName={clinicName}
                />
              </button>
            </div>
          </Scaled>
        </div>
        <p className="text-[11.5px] text-muted">A4 com duas vias A5 lado a lado · papel sempre branco</p>
      </div>
    );
  }

  const dims = doc.format === "A5" ? A5 : A4;
  return (
    <div className="flex flex-col items-center gap-3">
      <Scaled scale={scale} width={dims.w} height={dims.h}>
        <PreviewPage
          doc={doc}
          logoUrl={logoUrl}
          watermarkUrl={watermarkUrl}
          pageNumber={page}
          totalPages={totalPages}
          variant={doc.format === "A5" ? "A5" : "A4"}
          viaIndex={totalPages > 1 ? page - 1 : null}
          clinicName={clinicName}
        />
      </Scaled>
      <p className="text-[11.5px] text-muted">
        {doc.format === "A5" ? "A5 (148 × 210 mm)" : "A4 (210 × 297 mm)"} · papel sempre branco · prévia ilustrativa com dados fictícios
      </p>
    </div>
  );
}
