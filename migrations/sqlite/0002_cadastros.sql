-- OdontoClinic Pro — migração 0002 (cadastros base: cadeiras e catálogo de procedimentos)
-- Convenções: UUID em TEXT, timestamps UTC ISO-8601 em TEXT, dinheiro em centavos (INTEGER).

-- ---------------------------------------------------------------------------
-- Cadeiras / consultórios
-- ---------------------------------------------------------------------------
CREATE TABLE chairs (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    color       TEXT NOT NULL DEFAULT '#0D9488',
    sort_order  INTEGER NOT NULL DEFAULT 0,
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
CREATE INDEX idx_chairs_active ON chairs (active, sort_order);

INSERT INTO chairs (id, name, color, sort_order, active, created_at, updated_at)
VALUES ('00000000-0000-4000-8000-000000000401', 'Consultório 1', '#0D9488', 1, 1,
        strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));

-- ---------------------------------------------------------------------------
-- Catálogo de procedimentos (seed completo, preços de referência em centavos)
-- ---------------------------------------------------------------------------
CREATE TEMP TABLE _seed_procedures (
    n            INTEGER PRIMARY KEY,
    category     TEXT NOT NULL,
    name         TEXT NOT NULL,
    duration_min INTEGER NOT NULL,
    price_cents  INTEGER NOT NULL
);

INSERT INTO _seed_procedures (n, category, name, duration_min, price_cents) VALUES
 (1,  'Diagnóstico',      'Consulta de avaliação clínica',                    30, 12000),
 (2,  'Diagnóstico',      'Radiografia periapical',                            15,  3500),
 (3,  'Diagnóstico',      'Radiografia panorâmica',                            15,  9000),
 (4,  'Diagnóstico',      'Radiografia interproximal (bite-wing)',             15,  3500),
 (5,  'Diagnóstico',      'Modelo de estudo (por arcada)',                     30,  6000),
 (6,  'Diagnóstico',      'Documentação ortodôntica completa',                 40, 25000),
 (7,  'Diagnóstico',      'Teste de vitalidade pulpar',                        15,  3000),
 (8,  'Preventiva',       'Profilaxia (limpeza)',                              30, 12000),
 (9,  'Preventiva',       'Aplicação de flúor',                                20,  8000),
 (10, 'Preventiva',       'Selante (por dente)',                               20,  7000),
 (11, 'Preventiva',       'Orientação de higiene bucal',                       15,  5000),
 (12, 'Preventiva',       'Remoção de tártaro (por sextante)',                 30, 10000),
 (13, 'Restauradora',     'Restauração em resina (1 face)',                    30, 14000),
 (14, 'Restauradora',     'Restauração em resina (2 faces)',                   40, 18000),
 (15, 'Restauradora',     'Restauração em resina (3 faces ou mais)',           50, 23000),
 (16, 'Restauradora',     'Restauração em amálgama (1 face)',                  30, 11000),
 (17, 'Restauradora',     'Restauração em amálgama (2 faces ou mais)',         45, 16000),
 (18, 'Restauradora',     'Restauração provisória',                            20,  8000),
 (19, 'Restauradora',     'Núcleo de preenchimento',                           30, 18000),
 (20, 'Restauradora',     'Pino de fibra de vidro',                            40, 25000),
 (21, 'Endodontia',       'Capeamento pulpar',                                 30, 12000),
 (22, 'Endodontia',       'Pulpotomia',                                        40, 22000),
 (23, 'Endodontia',       'Tratamento endodôntico unirradicular',              60, 45000),
 (24, 'Endodontia',       'Tratamento endodôntico birradicular',               80, 60000),
 (25, 'Endodontia',       'Tratamento endodôntico multirradicular',            90, 75000),
 (26, 'Endodontia',       'Retratamento endodôntico unirradicular',            80, 55000),
 (27, 'Endodontia',       'Retratamento endodôntico multirradicular',         100, 85000),
 (28, 'Periodontia',      'Raspagem supragengival (por sextante)',             30, 10000),
 (29, 'Periodontia',      'Raspagem subgengival (por sextante)',               40, 15000),
 (30, 'Periodontia',      'Gengivectomia (por sextante)',                      40, 20000),
 (31, 'Periodontia',      'Cirurgia periodontal (retalho)',                    60, 35000),
 (32, 'Periodontia',      'Enxerto gengival',                                  60, 50000),
 (33, 'Cirurgia',         'Exodontia simples',                                 30, 12000),
 (34, 'Cirurgia',         'Exodontia de terceiro molar',                       60, 30000),
 (35, 'Cirurgia',         'Exodontia de dente incluso',                        60, 35000),
 (36, 'Cirurgia',         'Frenectomia lingual',                               30, 20000),
 (37, 'Cirurgia',         'Frenectomia labial',                                30, 18000),
 (38, 'Cirurgia',         'Biópsia de tecido mole',                            30, 25000),
 (39, 'Cirurgia',         'Sutura',                                            15,  5000),
 (40, 'Prótese',          'Coroa em metalocerâmica',                           60, 80000),
 (41, 'Prótese',          'Coroa em zircônia',                                 60, 120000),
 (42, 'Prótese',          'Coroa em resina provisória',                        30, 25000),
 (43, 'Prótese',          'Faceta em porcelana',                               60, 90000),
 (44, 'Prótese',          'Coroa sobre implante',                              60, 120000),
 (45, 'Prótese',          'Prótese parcial removível',                         60, 150000),
 (46, 'Prótese',          'Prótese total',                                     60, 180000),
 (47, 'Prótese',          'Núcleo metálico fundido',                           40, 30000),
 (48, 'Prótese',          'Ajuste de prótese',                                 20,  8000),
 (49, 'Prótese',          'Conserto de prótese',                               30, 15000),
 (50, 'Ortodontia',       'Instalação de aparelho fixo',                       60, 30000),
 (51, 'Ortodontia',       'Manutenção ortodôntica mensal',                     30, 12000),
 (52, 'Ortodontia',       'Aparelho móvel (por arcada)',                       40, 60000),
 (53, 'Ortodontia',       'Planejamento ortodôntico',                          40, 25000),
 (54, 'Ortodontia',       'Contenção ortodôntica fixa',                        30, 15000),
 (55, 'Implantodontia',   'Avaliação para implante',                           30, 15000),
 (56, 'Implantodontia',   'Instalação de implante unitário',                   60, 150000),
 (57, 'Implantodontia',   'Instalação de implante múltiplo (por implante)',    60, 130000),
 (58, 'Implantodontia',   'Enxerto ósseo (por sítio)',                         60, 80000),
 (59, 'Implantodontia',   'Levantamento de seio maxilar',                      90, 120000),
 (60, 'Implantodontia',   'Prótese protocolo (por arcada)',                    90, 250000),
 (61, 'Estética',         'Clareamento dental de consultório',                 60, 40000),
 (62, 'Estética',         'Clareamento dental caseiro (moldeiras + gel)',      30, 20000),
 (63, 'Estética',         'Cirurgia plástica gengival',                        40, 30000),
 (64, 'Estética',         'Avaliação de harmonização orofacial',               30, 15000),
 (65, 'Estética',         'Aplicação de toxina botulínica',                    30, 60000),
 (66, 'Odontopediatria',  'Consulta odontopediátrica',                         30, 10000),
 (67, 'Odontopediatria',  'Profilaxia infantil',                               20,  9000),
 (68, 'Odontopediatria',  'Aplicação de flúor infantil',                       15,  7000),
 (69, 'Odontopediatria',  'Selante infantil',                                  20,  7000),
 (70, 'Odontopediatria',  'Restauração em resina infantil',                    30, 12000),
 (71, 'Odontopediatria',  'Pulpotomia em dente decíduo',                       40, 20000),
 (72, 'Odontopediatria',  'Exodontia de dente decíduo',                        20,  8000),
 (73, 'Urgência',         'Atendimento de urgência',                           30, 15000),
 (74, 'Urgência',         'Acesso endodôntico de urgência',                    30, 20000),
 (75, 'Urgência',         'Imobilização dentária',                             30, 12000);

INSERT INTO procedures (id, category, code, name, description, default_duration_min, active, created_at, updated_at)
SELECT printf('00000000-0000-4000-8000-%012x', 5000 + n),
       category,
       printf('PRO-%03d', n),
       name,
       NULL,
       duration_min,
       1,
       strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
       strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
FROM _seed_procedures;

INSERT INTO price_table_items (id, price_table_id, procedure_id, price_cents, lab_cost_cents, commission_override_bps, active, created_at, updated_at)
SELECT printf('00000000-0000-4000-9000-%012x', n),
       '00000000-0000-4000-8000-000000000201',
       printf('00000000-0000-4000-8000-%012x', 5000 + n),
       price_cents,
       NULL,
       NULL,
       1,
       strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
       strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
FROM _seed_procedures;

DROP TABLE _seed_procedures;
