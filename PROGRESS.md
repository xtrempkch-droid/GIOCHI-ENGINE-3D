# Estado — GIOCHI-ENGINE

**Estado corrente: Salto C, Fase 43 concluída** — ver
[Salto C — GIOCHI RACER](#salto-c--giochi-racer-fases-4146) e
[Fase 43 — adversários, grelha e classificação](#fase-43--adversários-grelha-e-classificação).
Antes dela, o Stability Pack (S1 e S2 concluídas): a régua está em
[docs/STABILITY_DOD.md](docs/STABILITY_DOD.md) e o estado em
[Status Stability Pack](#status-stability-pack-s1s5). O Salto B está fechado e fica
registado na íntegra.

## Issue #23 — artefato consumível para o launcher

| Item | Estado | Verificado por |
|---|---|---|
| Opção B: release com `.tar.gz` da crate + `sha256` | **feito** | `scripts/package-engine-source.sh` gera o workspace autônomo (só `giochi-engine` e `giochi-engine-3d`) + `SHA256SUMS` e **verifica compilando de dentro do arquivo extraído**, com SDL2 bundled e com `sdl2-system`; o job `package-source` do `release.yml` anexa ao release e o job `release` depende dele. O primeiro `v0.5.3` não o trazia (foi construído antes do commit de empacotamento); o release refeito a partir da tag traz |
| Opção C: dependência git por tag | **verificado** | consumidor temporário com `giochi-engine-3d = { git = "file:///tmp/...", tag = "v0.5.1-proof", default-features = false, features = ["sdl2-system"] }` compilou (`cargo check`) |
| Opção A: publicar em registry | **não oferecida** | exige token/registro; documentado o que faltaria |
| `sdl2-system` documentado | **feito** | `docs/CONSUMING.md` + `docs/CROSS_COMPILE.md` §"Linking the SDL2 already in the image"; o script de empacotamento compila a combinação |
| `RenderContext3D` sem `RenderContext` 2D | **confirmado** | `tests/context_smoke.rs` e todos os exemplos 3D criam só `Platform`/`Window`/`RenderContext3D` (ADR-037) |
| `GIOCHI_RENDER_SCALE` (escala inicial sem teclado) | **implementado** | lido em `RenderContext3D::new`, com teste de parsing; `mini_fps` não sobrescreve mais o valor com `1.0` por omissão |
| `set_render_scale` tem efeito real em 640×480 | **medido** | R35S, 2026-12-02: `render_ms` 5,78 → 4,63 (0,75) → 3,70 (0,50), −20 % / −36 %; fps fica no cap de 60 Hz porque há folga. Tabela em `docs/PERF_LOG.md` |

O critério de pronto da ferramenta, para a issue #10 do app: o artefato da opção B é
gerado e verificado no CI a cada tag, e as três garantias pedidas estão medidas ou
provadas por teste. O que o app ainda não deve assumir: skinning e áudio sem SDL2_mixer
(ver as pendências abaixo).

## Versão 0.5.3 — e o defeito medido na `v0.5.2`

**Medido:** a tag `v0.5.2` aponta para `aff826b`, cuja árvore declara `version = "0.5.1"`
(`git show v0.5.2:Cargo.toml`), e não existe seção `[0.5.2]` no changelog. O release
publicado entrega uma biblioteca cujo `giochi_engine_version()` responde `0x0005_0001` sob
um asset chamado 0.5.2. `scripts/check-version.sh` não pegava porque comparava os arquivos
**entre si**, nunca com a tag.

Correção, em duas partes:

1. a árvore passou a **0.5.3** — o próximo release. `v0.5.2` não é reaproveitada: a tag já
   aponta para um commit que não contém este trabalho, e mover uma tag publicada é pior que
   publicar a seguinte;
2. `scripts/check-version.sh --tag vX.Y.Z` (e `GITHUB_REF_NAME` quando é tag) falha quando a
   versão do workspace não bate com a tag. `ci.yml` ganhou o comentário do caso e o
   `release.yml` roda o gate **antes de construir**, como passo bloqueante.

O bump em si: os 8 manifests, os pins de path, `VERSION_PATCH`, os exemplos de versão
empacotada no header, `docs/C_ABI_CONTRACT.md`, `docs/LUA_BINDING.md`, `README.md`,
`docs/CONSUMING.md` e o `CHANGELOG.md` (o corpo que estava em `[Unreleased]` virou a seção
0.5.3).

Um teste **passou a falhar** por causa do bump e foi corrigido em vez de contornado:
`version_is_packed_as_major_minor_patch` fixava `0x00_05_01`, então todo release deixava a
suíte vermelha por uma mudança correta. Ele agora deriva o valor esperado das constantes.

Artefato regerado: `dist/giochi-engine-0.5.3-source.tar.gz`, verificado compilando de dentro
do arquivo extraído (bundled e `sdl2-system`); `aarch64` release fecha com glibc floor 2.35.

**O primeiro `v0.5.3` publicado não era 0.5.3.** O run `47069127685` foi despachado a partir
de `28508bd` (o commit do bump de dependências), cuja árvore ainda dizia `0.5.1`: o
`include/giochi.h` do arquivo traz o exemplo `0.5.1` e o tarball não tem `docs/regras.md`.
A tag, essa, aponta para `7bd65ae`. O release foi refeito **a partir da tag**, com
`check-version.sh --tag` a bloquear antes do build; os assets passam a ser 0.5.3 e incluem o
arquivo de código-fonte com `SHA256SUMS`. Uma tag `v0.5.3.1` é recusada pelo mesmo gate — a
versão do workspace tem três componentes.

## Issue #29 — `GlContext` a partir de uma janela SDL do chamador

Medido: `giochi_engine::Window` **possui** a janela e `into_parts` é `pub(crate)`, portanto
um app com o seu próprio `sdl2::video::Window` — o launcher — não tinha caminho para o
`RenderContext3D`. O `sdl_window()` já era público, o que tornou o refactor curto.

`create` e `create_with_presentation_mode` passam a delegar em
`create_from_sdl` / `create_from_sdl_with_presentation_mode`, que recebem
`&sdl2::video::Window`. Um só corpo, sem `Window` do motor no meio — os construtores
antigos mantêm a assinatura e o comportamento.

A janela precisa de `.opengl()`: os atributos `SDL_GL_*` são process-global e lidos quando
a janela é criada. Sem o flag, o SDL recusa e a mensagem nomeia GL — o teste negativo
verifica isso, porque um erro vazio mandaria o chamador procurar no sítio errado.

**Não** se suporta um pintor 2D e um contexto GL na mesma janela: o `SDL_Renderer` e o GL
disputam o backbuffer e em alguns drivers o 2D cai para software. O arranjo documentado é
o da issue: 3D num FBO, `read_pixels`, e apresentar como textura no pintor.

Verificado (headless, `SDL_VIDEODRIVER=offscreen`): 5 testes em `context_smoke`, incluindo
os dois novos — janela do chamador → contexto → `RenderContext3D` com `drawable_size`
válido, e janela sem `opengl()` → erro que menciona GL. O CI já corria este ficheiro com
`offscreen`, portanto os testes novos entram sem alterar o workflow.

## Issue #19 — ABI 8 (skinning) e `pure-rust-codecs`

Decidido pelo dono em 2026-12-13: ABI v8 com `joints[4]`/`weights[4]` explícitos, e a
feature de codecs feita já em vez de esperar.

### Skinning (ABI 8)

`GiochiVertex3D` cresce de 40 para 48 bytes; o `_reserved[2]` continua. **Pesos todos
zero = não skinned** é a regra que mantém compatibilidade: um consumidor ABI 7 que zerava
a struct inteira desenha exatamente como antes, e o motor nem aloca o buffer de skin nesse
caso.

Medido: `sizeof(GiochiVertex3D) == 48` no `c_smoke_3d`; `c_smoke_3d` desenha com
`GIOCHI_SHADER_SKINNED` e dois ossos identity; `abi 8` no `ffi-smoke` (C e Python).

Desenho: `SkinVertex` (8 bytes) num VBO separado, atributos 7/8, `u8x4` normalizado para
os pesos. `skinned.vert` usa `u_bones[32]` e `u_skinned`; o GLSL ES 1.00 não indexa array
de uniformes com valor de atributo, por isso `bone_matrix()` percorre o array com limites
constantes e um índice acima de 31 cai no identity.

O limite de 32 ossos custa 128 vectores de uniforme de vértice; o R35S reporta 4088.

### `pure-rust-codecs`

O bloqueio que eu tinha descrito era da `image` 0.25.10 (MSRV 1.88). A **0.25.9 declara
1.85**, abaixo do piso de 1.86 do crate — o pin é `=0.25.9` e o gate de MSRV passou a
verificar a combinação.

Um só `render::decode` serve os três caminhos: SDL2_image (padrão), `image`, ou nenhum
(erro que nomeia as features). `sdl2/image` deixou de ser incondicional no workspace e
passou a feature `sdl2-image`, presente no `default` de todos os crates — nada muda para
quem não pede nada.

`giochi-engine-3d` mantém SDL2_image: o carregador de texturas 3D usa-o e portá-lo não faz
parte deste item. Verificado: `cargo build -p giochi-engine --no-default-features
--features sdl2-bundled,pure-rust-codecs` compila e os testes de decodificação (incluindo
um BMP real) passam nos dois caminhos.

## Publicado no crates.io — 2026-12-13

`giochi-engine` e `giochi-engine-3d` **0.5.6** estão no registry (HTTP 200 nas duas,
`max_version=0.5.6`). Fecha a opção A da issue #23, que estava deliberadamente não
oferecida; a opção B (tarball + `SHA256SUMS`) continua a ser a recomendada.

Prova: um consumidor externo, sem `path` nem `git`, com
`giochi-engine-3d = { version = "0.5.6", default-features = false, features = ["sdl2-system"] }`
compilou e correu:

```text
$ cargo run
giochi-engine-3d 0.5.6 from crates.io; cube = 24 vertices, 36 indices
```

Os outros três crates (`giochi-net`, `giochi-engine-capi`, `giochi-engine-lua`) não estão
publicados; o mínimo que o launcher precisa são estes dois.

Medido no caminho:

- o primeiro upload falhou com `[28] Timeout was reached` e o registry confirmou que nada
  tinha entrado -- repetir passou. Uma falha de rede num upload não deixa estado parcial;
- `giochi-engine` apareceu no índice antes de `giochi-engine-3d` ser publicado, o que valida
  a espera por camada: sem ela o segundo crate falharia a resolver o primeiro;
- `docs.rs` ainda respondia 404 no momento da publicação (a compilar). O `giochi-engine`
  compila SDL2 do código-fonte lá, por isso o `[package.metadata.docs.rs]` fixa
  `sdl2-bundled`.

O `scripts/publish.sh` ficou com o ciclo completo: `--check` sem token, `--publish
[--minimal]`, guarda para ficheiro de token malformado, tag comparada por **conteúdo das
crates** e não por commit, e re-execução depois de publicar sai com 0 a explicar que uma
versão nunca é substituível.

## Issue #26 — o aviso de rotação do painel era falso

Medido no x55 com a imagem `GIOCHI-SYSTEM 1263fc6` (2026-12-13). O `libSDL2` dessa imagem
traz `0001-kmsdrm-rotacao-do-painel.patch` (`b4f2244`) e apresenta o quadro girado:

```text
INFO: KMSDRM: painel 'Left Side Up' -> apresentar girado 270 graus
INFO: KMSDRM: apresentando em 1280x720 (o painel e' 720x1280)
```

A engine desenhar direita é o comportamento **correto**, mas `Platform::new` avisava
`the picture will be turned` só porque `fbcon=rotate:3` existe no kernel — um alarme a
apontar para um defeito que já não existe, herdado pelos quatro jogos do `GIOCHI-GAMES`.

Correção: `RotationReport::decide(rotação, modo_entregue)` compara o ângulo declarado com o
modo que o toolkit efetivamente entregou — paisagem significa que ele girou, retrato
significa que ninguém girou, e um modo ilegível não autoriza nenhuma das duas afirmações.
`Platform::new` passa a emitir `info` no primeiro caso, `warn` só no segundo.

Verificado: 6 testes novos em `platform::rotation` (incluindo o caso medido
`QuarterTurnCcw` + `1280x720` → `HandledByToolkit` e o modo quadrado), 75 suites de teste,
clippy `-D warnings`, fmt, `c_shape` (R1: `RotationReport` é `#[repr(C)]`) e o gate de MSRV.

## MSRV — o gate que faltava reprovou o próprio `main`

O PR #25 do dependabot (`egui` 0.33.3 → 0.38.0) ficou vermelho com 33 erros de
compilação e uma causa mais funda: **`egui` 0.38 declara Rust 1.95**, contra o piso de
1.88 do workspace. Medido em 2026-12-13:

```text
$ cargo +1.86.0 check -p giochi-engine --features devtools     # com egui 0.38
error: rustc 1.86.0 is not supported by the following packages:
  egui@0.38.0 requires rustc 1.95
  epaint@0.38.0 requires rustc 1.95
  vello_cpu@0.4.0 requires rustc 1.89
```

O `Cargo.toml` já documentava a decisão e citava o PR #9 (0.37.0), fechado pelo mesmo
motivo — mas sem regra de ignore o dependabot voltou com #25. E, mais grave: **nenhum gate
verificava o MSRV**, e todos os runners usam `stable` (1.100).

**O gate reprovou o `main` à primeira execução** — três crates com `rust-version` falso:

| Crate | Declarado | Real | Causa |
|---|---|---|---|
| `giochi-editor` | 1.88 | **1.91** | `notify` 9.0.0 (bump do dependabot) declara 1.91 |
| `giochi-engine-capi` | 1.86 | **1.90** | `physics-2d` → `nalgebra` 0.35 (1.89), `ordered-float` 5.5.1 (1.90) |
| `giochi-racer` | 1.88 | **1.90** | a mesma cadeia, `physics-3d` |

Correções: `notify` voltou a `=8.2.1` (1.85) com `notify-types` 2.1.0, o que devolve
`hot_reload` aos 1.86 do `giochi-engine`; `giochi-engine-capi` e `giochi-racer` passam a
declarar 1.90. `giochi-engine`/`giochi-engine-3d` mantêm 1.86 porque a física não está nas
features por omissão.

`cargo metadata` e `cargo tree` devolvem 0 na árvore que viola (medido); só um build
apanha. Daí `scripts/check-msrv.sh` compilar em vez de inspecionar o grafo — e dar a cada
toolchain o seu `CARGO_TARGET_DIR`, porque partilhar um encheu o disco a 100 % e o build
passou a falhar com ENOSPC em vez da mensagem de MSRV.

Verificado: as 11 combinações passam (`giochi-engine` 1.86 default e `hot_reload`,
1.88 `devtools`; `giochi-engine-3d` 1.86 default e 1.88 `hud`; editor/demo/lua 1.88;
capi/racer 1.90; net 1.86). ADR-046 emendado com a tabela corrigida.

## crates.io — o `403` da issue #23 era falso, e o metadado estava errado

**Medido em 2026-12-13.** A issue #23 citava `curl .../crates/giochi-engine-3d` → `403`
como prova de que a crate não é publicada. A conclusão está certa; a prova não vale nada:
o crates.io responde **403 a qualquer pedido sem `User-Agent`**, para todas as crates.

| Pedido | `giochi-engine-3d` | `serde` (controlo) |
|---|---|---|
| sem `User-Agent` | 403 | **403** |
| com `User-Agent` | **404** | 200 |

O `serde` é o que separa as duas leituras: sem um controlo, `403` é indistinguível de
"não existe". `scripts/check-registry.sh` faz essa consulta primeiro e **aborta** se o
controlo não responder 200, em vez de reportar "não publicado" a partir de um endpoint
bloqueado. Estado atual: as cinco crates respondem 404 (deliberado; opção B é a suportada).

**Defeito real corrigido:** `repository` apontava para `xtrempkch-droid/GIOCHI-SYSTEM`,
que não contém este código — uma crate publicada mandaria os links do crates.io e do
docs.rs para o projeto errado. Passou a `xtrempkch-droid/GIOCHI-ENGINE-3D`, confirmado no
`Cargo.toml` do pacote gerado.

**Prontidão para publicar, medida:** `cargo publish --dry-run -p giochi-engine` embala
110 ficheiros (1,1 MiB) e verifica compilando de dentro do arquivo. Todos os crates têm
`description`, `license`, `readme`, `rust-version`, `repository`, e cada dependência de
path tem `version` correspondente. Publicar exige só um token, e a ordem é forçada:
`giochi-engine` → `giochi-engine-3d`/`giochi-net` → `giochi-engine-capi`/`giochi-engine-lua`.

`scripts/publish.sh --check` mede isso sem token. Resultado em 2026-12-13: `giochi-engine`
e `giochi-net` com dry-run OK; os outros três **bloqueados** por
`no matching package named giochi-engine` — o `cargo publish` resolve dependências do
registry, nunca do workspace, portanto a camada de baixo tem de existir primeiro.
`--publish` recusa árvore suja, HEAD fora da tag `v<versão>` e versão já publicada.

O mínimo para o launcher são **dois** crates (`giochi-engine`, `giochi-engine-3d`).
Conta e token são do dono; nada no repositório os pode fornecer.

**Yanked:** o lockfile fixava `serde`/`serde_core`/`serde_derive` 1.0.229 e
`pin-project-lite` 0.2.17, ambos yanked. Subiram para 1.0.230 e 0.2.19 (0 avisos, 75
suites verdes, clippy limpo). `owned_ttf_parser` 0.25.1 permanece yanked por necessidade
medida: 0.25.3 quebra o `ab_glyph` com `field 'face' of struct 'PreParsedSubtables' is
private`.

## Cross-compile ARM64 — sysroot extraído, não multiarch

`install-arm64-deps.sh` fazia `apt-get install libsdl2-*:arm64`, o que regista pacotes arm64
no dpkg do runner. Medido, falha de duas maneiras: `E: Unable to correct problems, you have
held broken packages` (job `47069509690`, 2026-12-03) e, numa imagem limpa,
`/usr/bin/python3.12: Exec format error` — um `postinst` arm64 a correr num core x86_64. A
closure dos `-dev` é insatisfazível por desenho: `libglib2.0-dev:arm64` depende de
`libglib2.0-dev-bin:arm64`, que a Ubuntu só publica para o host.

O script passou a **extrair**: resolve a closure de runtime com
`apt-get install --print-uris`, descarrega os `.deb` arm64 (runtime + os quatro `-dev`) e
extrai com `dpkg -x` para um sysroot; nenhum pacote arm64 entra no dpkg do host.
`build-aarch64.sh` passou a emitir `-Wl,-rpath-link` para cada directoria do sysroot com
`.so`, porque `-L` só encontra a biblioteca nomeada na linha de comando e o `ld` resolve os
`DT_NEEDED` por `-rpath-link` — sem isso: `undefined reference to png_read_image@PNG16_0`.

O mesmo sysroot serve o QEMU: inclui `libegl1`, `libgles2`, `libegl-mesa0`,
`libgl1-mesa-dri` e `libgbm1`, e recria `/lib -> usr/lib` (merged-/usr vem dos `postinst`,
não de um `.deb`). O job `link` exporta `CROSS_SYSROOT` da última linha do script e o
`qemu-smoke.sh` usa-o como raiz do QEMU.

Validado num `ubuntu:24.04` limpo, com os passos exactos dos jobs: 113 pacotes extraídos,
`--workspace --all-targets` ligado (`aarch64 build OK`, glibc 2.35) e o smoke dos três
binários passou — `giochi-demo` 30 frames no driver `dummy`, `giochi-racer` 30 frames no
`offscreen`, e `gpu_info` a reportar `llvmpipe` (esperado sob QEMU).

## Issues #13, #18, #19 e #23 — estado

**Fechadas:** #13 (bloom), #18 (regras de engenharia) e #23 (artefato consumível).
**Aberta com escopo reduzido:** #19, agora só o skinning glTF (até 32 ossos), que exige um
segundo layout de vértice na ABI.

Entregue nesta sessão, com a verificação que cada item teve. O que **não** foi feito está
listado em "Pendente", pelo R10 do [documento de regras](docs/regras.md).

| Item | Estado | Verificado por |
|---|---|---|
| #19 §2.1 — frustum culling automático | **feito** | 11 testes de unidade (`math3d::frustum`) + 3 de integração em `mesh_pipeline` (malha atrás da câmera incrementa `frame_culled_draws` e pinta 0 pixels; instâncias descartadas uma a uma) |
| #19 §2.1 — fog linear e exponencial | **feito** | 8 testes de unidade (`render3d::fog`) + 2 de pixel (`tests/fog_render.rs`) + teste de shader que exige `u_fog_*` nos quatro built-ins |
| #13 — efeito blur/bloom | **feito** | 5 testes de unidade (`render3d::bloom`) + 2 de pixel com `end_frame` (`tests/bloom.rs`, incluindo com `render_scale` 0.5) |
| #19 §2.2 — OBJ multi-material (`usemtl`, `Kd`, `map_Kd`) | **feito** | `load_obj_primitives`/`load_obj_meshes`; 2 testes novos no loader (grupos separados, MTL ausente não derruba a geometria) |
| #18 — GPU por `GL_RENDERER` | **feito** | `renderer_is_software` com caso negativo em teste; `GIOCHI_STRICT_GPU`; exemplo `gpu_info`; gate no `hardware-check.sh` |
| #18 — áudio pela via do SDL2 | **feito** | `GIOCHI_AUDIO=silent`; o driver escolhido é logado (`audio driver: alsa`) e o `hardware-check.sh` reprova quando não é `alsa` |
| #18 — RSS e draws/quadro no R35S | **medido** | R35S em 2026-12-02: `mini_fps` 600 frames a 59,9 fps, `peak_rss_kb=23752` (23,2 MB), `culled=103`/quadro; racer 600 frames a 59,2 fps. Ver `docs/PERF_LOG.md` |
| #18 — GPU medida no aparelho (`GL_RENDERER`) | **medido** | `Mali-G31 (Panfrost)`, `GLES 3.1 Mesa 24.0.9`, `geometry_shader=false`, `MAX_VERTEX_UNIFORM_VECTORS=4088` |
| #18 — ADR-034 pode sair? | **medido, não removido** | `image_probe` no R35S: PNG e JPEG 1×1 decodificam sem flag; `stbi_symbols=0`. O contorno fica até a revisão de 2027-03-31 (ADR-080) |
| #19 §2.1 — fog no racer | **feito** | `Fog::linear(SKY, 90.0, 260.0)` no `giochi-racer`; 600 frames a 59,2 fps (cap de vsync), quadro capturado válido |
| #18 — condição de saída do ADR-034 | **registrado** | ADR-080: revisão em 2027-03-31, condicionada ao teste de decodificar PNG/JPEG 1×1 por `IMG_Load_RW` |
| #18 — adotar as regras | **feito** | `docs/regras.md` aponta para o documento base no commit `7eef035` |
| #19 §2.4 — smoke aarch64 no QEMU | **feito** | `scripts/qemu-smoke.sh` + etapa no `cross-compile.yml`; localmente o script faz `skipped` (sem QEMU) — o verde só existe no CI |

### Pendente (não implementado, e por quê)

- **Skinning glTF (até 32 ossos)**: exige `JOINTS_0`/`WEIGHTS_0` no vértice, o que muda o
  stride de 32 bytes e, com ele, o layout de `GiochiVertex3D` na C ABI v7. Fazer isso sem
  quebrar a ABI exige um segundo tipo de vértice e um shader próprio; é uma fase, não um
  patch.
- **Sub-malhas por primitiva dentro de um `GpuMesh`**: o glTF já sobe uma malha por
  primitiva (com material), que cobre o caso de uso; o índice de sub-malha dentro de um
  buffer único fica para quando houver um consumidor que precise de um draw por material
  sem trocar de VBO.
- **Feature `pure-rust-codecs` (#19 §2.3)**: `image` declara MSRV 1.88 e o `giochi-engine`
  promete 1.86 (ADR-046); uma implementação passa por `png`/`jpeg-decoder` individuais e
  por um caminho de áudio sem SDL_mixer, o que é uma fase própria.
- **`giochi-core` (#19 §2.5)**: refatoração interna de baixa prioridade; sem consumidor
  novo, mexer nos registries agora só adiciona risco.
- **Custo do fog separado do cap de vsync**: as duas pernas ficaram a 59–60 fps; a
  diferença de 0,15 ms/quadro está dentro do ruído. Para separar seria preciso um perfil
  sem vsync (o racer ainda não tem `--vsync off`). Registrado como não medido (R10).
- **Ganho de FPS do culling**: a cena medida (`mini_fps`) já estava limitada por vsync;
  o que se mediu foi a remoção de 103 submissões/quadro, não FPS. Uma cena limitada por
  CPU (many_draws) é a que revelaria o ganho.
- **Smoke QEMU verde no CI**: a etapa foi adicionada ao `cross-compile.yml`; localmente
  não há QEMU, então o verde só aparece no primeiro push que dispare o workflow.
- **Bloom**: implementado e testado por pixel, mas não ligado no racer (quatro passadas
  fullscreen a 640×480 num quadro que já está no cap de vsync).

## Salto B — Editor Visual (Fases 30–40)

**Pré-requisito do plano verificado:** Fases 0–29 concluídas (tabela do Growth Pack abaixo;
a 29 fechou como parcial apenas na recusa do bump para `egui` 0.37, com 0.33.3 aceite por
ADR-061). O Salto B começou em **2026-11-17**.

| Fase | Estado | Verificado |
|---|---|---|
| 30 — Bootstrap do editor | **concluída** (2026-11-17) | 14 testes de unidade + 1 de integração headless (3 frames, `SDL_VIDEODRIVER=dummy`); `cargo run -p giochi-editor -- --frames 120` abriu janela 1600×900 via x11 e desenhou 120 frames; `cargo build -p giochi-editor --release` verde |
| 31 — Viewport | **concluída** (2026-11-17) | 55 testes de unidade no editor + 1 smoke com cena + 1 teste de **pixels** (grid, 3 eixos, contorno de seleção, nada fora do retângulo); `--scene default.scene --frames 60` via x11 e 10 frames via dummy |
| 32 — Hierarchy + seleção | **concluída** (2026-11-17) | 1 teste de ícones (8 PNG) + testes de `picker` (raio→AABB, unproject) e de `Hierarchy`; clique/Ctrl+clique/duplo-clique no viewport e na árvore; ícones carregados com `painter.image` (UV explícito, ADR-064) |
| 33 — Inspector (**MVP do editor**) | **concluída** (2026-11-17) | 94 testes de unidade no editor (Euler↔quatérnio, editores sem input não alteram nada, multi-seleção, MVP gravar/reabrir) + smoke + pixels; execução real com o inspector desenhado a 90 frames |
| 34 — Asset browser | **concluída** (2026-11-17) | 127 testes de unidade no editor + 5 de integração do fluxo de projeto; `editor_project_demo` imprime `project=ok`; editor aberto com `--project … --scene …` a 90 frames |
| 35a — Gizmos (translate + rotate) | **concluída** (2026-11-17) | 167 testes de unidade no editor + teste de **pixels** `the_gizmo_reaches_the_framebuffer`; arrasto medido em teste (`dragging_a_move_arrow_moves_the_node_by_the_dragged_distance`) |
| 35b — Gizmos (scale + AABB) | **concluída** (2026-11-17) | 183 testes de unidade no editor + teste de **pixels** `the_scale_gizmo_and_the_selection_box_reach_the_framebuffer`; arrasto por eixo e uniforme medidos em teste |
| 36 — Hierarquia (create/delete/duplicate/reparent) | **concluída** (2026-11-17) | 209 testes de unidade no editor + 4 de integração (`tests/node_editing.rs`: construir → editar → gravar → reabrir, ids não reutilizados, cópia independente, todos os tipos criados e apagados) |
| 37 — Undo/redo | **concluída** (2026-11-17) | 226 testes de unidade no editor (15 do `CommandStack`, merge de gesto, marcador de save) + `a_whole_drag_is_one_undo_step` e `ctrl_z_and_ctrl_y_walk_the_history` |
| 38 — Save/load, recentes, autosave | **concluída** (2026-11-17) | 256 testes de unidade no editor (12 de `settings`, 8 de autosave, 6 do quit prompt) + 6 de integração (`tests/session_flow.rs`: recentes através de reinício, crash → autosave → recuperação, autosave obsoleto, autosave desligado) |
| 39 — Play-in-editor | **concluída** (2026-11-17) | 15 testes de unidade no `PlayPlan` + 2 do preview + teste GL offscreen `play_render`; `--frames 5 --play-frames 3` abriu a janela GL e desenhou 3 frames na GPU real (`Played 3 frame(s) ... 1 mesh(es), 1 instance(s)`) |
| 40 — Build standalone + polimento | **concluída** (2026-11-17) | `scripts/package-editor.sh` + `verify-editor-package.sh` (manifest, versão, ícones, execução dentro do pacote); 272 testes de unidade no editor; `Help > Shortcuts/About` e `Edit > Preferences`; `--version` |

### Gates da Fase 30

Todos verdes, com o comando da raiz:

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — exit 0, incluindo os 15 testes
      novos do `giochi-editor`
- [x] `cargo doc --workspace --no-deps` — exit 0 (3 avisos pré-existentes: links de
      `DevTools::expanded_overlay`, `Theme::apply` e `epaint::Mesh`)
- [x] `scripts/gates.sh` completo (inclui `check-version.sh`, `check-features.sh`,
      `check-aarch64.sh` e os gates de documentação) — "All gates passed"
- [x] `cargo build -p giochi-editor --release` — 2m06s
- [x] `cargo run -p giochi-editor -- --frames 120` (x11) e o mesmo com
      `SDL_VIDEODRIVER=dummy`
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`
- [x] `ci.yml` ganhou o passo `Editor boot` (30 frames, dummy + software renderer);
      o ficheiro foi validado com um parse YAML

### Entregue na Fase 30

Crate novo `giochi-editor` (bin + lib), membro do workspace, versão 0.1.0:

| Ficheiro | O que faz |
|---|---|
| `src/lib.rs` | `EditorOptions`, `run()` — ciclo próprio: poll SDL → devtools → tradução egui → clear → tema/layout/consola → paint → present |
| `src/main.rs` | `--frames N`, `--help`, códigos de saída distintos para uso inválido |
| `editor/editor_state.rs` | `EditorState` (cena, seleção `EntityId`, `EditorMode`, dirty, painéis, quit), `window_title()` com o `*` de dirty |
| `editor/layout.rs` | barra de menus, Hierarchy/Inspector/Asset Browser redimensionáveis, viewport preto; devolve `LayoutMetrics { viewport_rect }` (a Fase 31 precisa dele para raycast) |
| `editor/theme.rs` | `EditorTheme::dark()` — paleta e escala tipográfica do editor, separada dos temas de jogo da Fase 21 |
| `assets/icons/` | 4 ícones (mesh/light/camera/group) em 16×16 e 24×24, PNG RGBA |
| `tests/editor_smoke.rs` | boot headless real: janela + renderer + backend egui + 3 frames |
| `docs/EDITOR_USER_GUIDE.md` | guia da fase: abrir, layout, teclas, consola, arquitetura, pendências |

Menu: `File`, `Edit`, `View`, `Play`, `Help` abrem. As entradas de fases futuras estão
**desativadas** com tooltip da fase; funcionam já `File > Exit`, `Esc`, o botão de fechar, e
os três toggles de `View`. `F2` abre a consola da Fase 20 no painel inferior.

Janela: 1600×900, redimensionável (`RenderContext::set_resizable`), título gerido pelo
estado (`giochi-editor v0.1.0` sem cena; `giochi-editor — <stem>[*]` com cena).

### Estrutural — o backend egui passou a ser API de host (ADR-062)

O editor não duplica pintura: `giochi_engine::ui::{EguiBackend, translate_event}` passaram
de `pub(crate)` a públicos, e `RenderContext::set_resizable` foi acrescentado. É a única
mudança na engine nesta fase e é **aditiva** — o ciclo, a consola e a UI da cena continuam a
usar o mesmo backend privado do `Engine`. `EguiBackend` ganhou `Default` (o clippy exigiu
trocar `unwrap_or_else(EguiBackend::new)` por `unwrap_or_default()` no `Engine`).

### Desvio consciente ao plano: `rfd` adiado para a Fase 31

A lista de dependências da Fase 30 inclui `rfd`, mas a fase não abre nenhum diálogo de
ficheiro — `File > Open Scene` só existe na Fase 31. Adiar evita compilar `ashpd`/D-Bus e a
sua árvore num crate que ainda não os usa; o `Cargo.toml` regista a decisão. Também não se
usou `egui-sdl2` (o plano sugeria): a ADR-052 já o tinha recusado por MSRV e por duplicar o
`glow`.

### Notas de arquitetura

- O ciclo é do editor, não do `Engine::run_current`: um editor não tem passo fixo nem pilha
  de cenas. Janela, renderer, mixer e consola continuam a ser da engine.
- `Esc` fecha a consola quando ela está aberta (o evento consumido pelos devtools não chega
  ao editor); um campo de texto com foco também retém `Esc` — a Fase 36 (rename inline)
  depende disso.
- `LayoutMetrics::viewport_rect` é devolvido, não recalculado: a Fase 32 (raycast) e a 35
  (gizmos) vão precisar do mesmo retângulo.
- Os painéis mostram a fase que os preenche, em vez de ficarem mudos; esconder um painel
  devolve o espaço ao viewport (testado medindo o retângulo central em duas configurações).

### A Production Pack (25–29 **do plano**) não existe neste repositório — resolvido pela opção A

O plano do Salto B assume que as Fases 25–29 foram a Production Pack: loader glTF/GLB,
material system (normal/emissive/roughness), formato de cena JSON, save/load versionado,
câmaras (follow/shake/cutscene) + A*, audio buses + i18n. E manda **recusar** o editor se
alguma delas faltar, porque "o editor depende de formato de cena e save/load".

As Fases 25–29 **deste** repositório foram outra coisa — release 0.5.0, o wire v2 do
`giochi-net` (issue #8), a correcção do CI de release, o `mdns-sd` 0.21 (PR #10) e o
`egui` 0.33.3 (PR #9). Verificado, não inferido:

| Item da Production Pack | Estado medido |
|---|---|
| loader glTF/GLB | **ausente** — nenhuma dependência `gltf`; o crate 3D só tem `tobj` (OBJ) |
| material system | **ausente** — não existe `Material` em `giochi-engine-3d/src` |
| formato de cena | **ausente** — nenhum ficheiro `.scene` no repositório |
| save/load versionado | **ausente** |
| câmaras follow/shake/cutscene, A*, buses de áudio, i18n | **ausentes** |
| `serde` num crate `giochi-*` | **ausente** — só entra pela dev-dependency `criterion` (`cargo tree -i serde`) |

A Fase 30 foi entregue porque **não consome nada** dessa pack: só precisou de janela,
renderer, backend egui e um layout. A Fase 31 é a primeira que consome: os critérios de
aceite falam em abrir "um `.scene` existente (criado na Fase 27)" e em `File > New Scene`
com cubo + luz + câmara carregados "do formato de cena da Fase 27".

**Decisão tomada:** opção **A** — a Fase 26.5, só o formato de cena, implementada em
`giochi-engine-3d::scene` (ADR-063). A Fase 30 foi entregue sem consumir nada da pack; a 31
consome o formato e ficou desbloqueada. Um formato de cena é estrutural — o `giochi-racer`
(Fases 41–45) tem de o ler sem depender do editor — e a R2 manda avisar em vez de o
improvisar dentro do editor. As opções que foram consideradas:

| Opção | O que é | Custo estimado |
|---|---|---|
| **A (feita)** — "Fase 26.5": formato de cena só | `giochi-engine-3d::scene`: `Scene`/`SceneNode` (`Id` estável `u64`, nome, parent, `Transform3D`, mesh path, material, light, camera), JSON via `serde` + `serde_json`, `version` + migração, round-trip testado | 1 sessão pequena |
| B — Production Pack completa | A + glTF/GLB + material PBR-lite + save/load com slots + câmaras + A* + buses + i18n | 4–6 sessões; é a Fase 25–29 do plano |
| C — formato dentro do editor | rejeitada: o jogo passaria a depender do editor para ler cenas | 1 sessão + dívida permanente |

A pack completa (**B**) continuava por fazer **quando esta secção foi escrita**: glTF/GLB,
materiais PBR-lite, save/load com slots, câmaras de jogo (follow/shake/cutscene), A*, buses
de áudio e i18n. Nada na Fase 31 dependia delas; a Fase 41 (carro e pista) depende de glTF, e
a 44 de buses. Foram entregues depois — a tabela de fecho está em
[Production Pack — fechada](#production-pack--fechada-pré-requisito-das-fases-41) mais abaixo,
e a lista item a item em `CHANGELOG.md`.

### Gates da Fase 31

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — 22 testes do formato de cena e 55 do editor
- [x] `cargo doc --workspace --no-deps`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor --example editor_default_scene` — `roundtrip=ok`
- [x] `cargo run -p giochi-editor -- --scene giochi-editor/assets/scenes/default.scene --frames 60` (x11)
- [x] `SDL_VIDEODRIVER=dummy … --frames 10` e o smoke com cena
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 31

| Ficheiro | O que faz |
|---|---|
| `giochi-engine-3d/src/scene/` | formato de cena versionado, JSON, ids estáveis, validação, gravação atómica (ADR-063) |
| `giochi-editor/src/editor/orbit_camera.rs` | câmara do viewport: yaw/pitch/distância, pan, zoom multiplicativo, `frame_aabb`, matrizes do motor |
| `giochi-editor/src/editor/viewport.rs` | projeção wireframe, grid, eixos, AABB por nó, contorno de seleção, clipping Liang–Barsky, leitura de input |
| `giochi-editor/src/editor/dialog.rs` | diálogo abrir/gravar em egui (sem `rfd`), listagem de `.scene`, `Up`/`Refresh` |
| `giochi-editor/src/editor/editor_state.rs` | cena, `new_scene`/`open_scene`/`save_scene_as`, enquadramento, status, diálogo |
| `giochi-editor/src/editor/layout.rs` | menus ligados, atalhos, status, interação do viewport, overlay de ajuda |
| `giochi-engine/src/render/renderer.rs` | `RenderContext::read_pixels_rgba` (para o teste de pixels) |
| `giochi-editor/tests/viewport_render.rs` | aceitação por **pixels**: grid, 3 cores de eixo, seleção, clipping |
| `giochi-editor/assets/scenes/default.scene` | a cena de `New Scene`, commitada |
| `giochi-editor/examples/editor_default_scene.rs` | grava, relê e confirma o round-trip |
| `docs/EDITOR_USER_GUIDE.md` | viewport, diálogo, atalhos, pendências |
| `docs/3D.md` §6 | o formato de cena e os seus invariantes |

### Desvio consciente ao plano: viewport em wireframe, sem FBO/GLES (ADR-064)

A Fase 31 pedia render-to-texture e avisava dos quirks em GLES 2.0. O editor pinta com
`sdl2::render`; o crate 3D abre o seu próprio contexto GL na mesma janela, e o renderer SDL
não expõe o contexto que usa. Partilhar contexto é não suportado; um segundo contexto com
`glReadPixels` por frame é exactamente o caminho que falha nos drivers Mali. Por isso o
viewport **projeta geometria e desenha linhas** no mesmo renderer dos painéis — a técnica do
`DebugDraw` da Fase 20, que o próprio plano sugeria para o grid. O que se perde:
pré-visualizar materiais e luz no editor (o jogo mostra-os). Fica registado como o único item
da fase trocado deliberadamente, e `viewport::draw` é a assinatura que uma FBO substituiria
na Fase 40 sem tocar no resto.

`rfd` também não entrou: no GIOCHI-OS não há portal, D-Bus de sessão nem GTK. O diálogo é
egui, funciona em KMSDRM e não acrescenta uma dependência nativa.

### Achado ao escrever o teste de pixels

`canvas.read_pixels(None, PixelFormatEnum::RGBA8888)` devolveu os bytes **rodados** neste
SDL/software renderer: limpar para `rgb(8,9,13)` e pedir RGBA8888 deu `[255,13,9,8]`; `RGB24`
deu `[8,9,13]`, o valor certo. `read_pixels_rgba` lê `RGB24` e expande, e o comentário
documenta a medição. Sem isto o teste do viewport falharia a olhar para a cor errada.

### Gates da Fase 32

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — 83 testes de unidade no editor
- [x] `cargo doc --workspace --no-deps`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene …default.scene --frames 90` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 32

| Ficheiro | O que faz |
|---|---|
| `editor/icons.rs` | carrega os PNG de `assets/icons` com SDL_image (APIs seguras), `ctx.load_texture`, fallback para letra colorida |
| `panels/hierarchy.rs` | `TreeSnapshot` (lista plana e possuída), `CollapsingHeader` por ramo, ícone por tipo, click/Ctrl+click/duplo-click |
| `gizmos/picker.rs` | `Ray`, `ray_through` (unproject via a **mesma** matriz que desenha), `ray_aabb` (slab) e `pick` (mais próximo) |
| `editor_state.rs` | `selected: Vec<EntityId>` (multi-seleção), `primary`, `is_selected`, `toggle_selection` |
| `viewport.rs` | `node_world_bounds` público (a caixa que se desenha é a que se clica), destaque de todos os selecionados |
| `lib.rs` | `apply_viewport_pick` (testável sem eventos SDL), ícones carregados uma vez, init do SDL_image |

### Achado ao correr o editor: UV fora de 0..1 nos ícones

O caminho `egui::Image` + `SizedTexture` produzia `uv = -0.035714` e o SDL recusava a
geometria ("Values of 'uv' out of bounds"), uma vez por ícone e por frame. Passou a usar
`painter.image` com UV explícito `0..1`: zero avisos e um quad menor. Isto só apareceu
porque o editor foi aberto — os testes de unidade não desenham ícones.

### Gates da Fase 33

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — 94 testes de unidade no editor
- [x] `cargo doc --workspace --no-deps`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene …default.scene --frames 90` (x11), inspector
      visível, zero avisos
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 33

| Ficheiro | O que faz |
|---|---|
| `panels/inspector.rs` | secções Transform/Mesh/Material/Light/Camera, editores reutilizáveis, `quat_to_euler_degrees`/`euler_degrees_to_quat`, escrita do nó alterado e dirty |
| `panels/mod.rs` | exporta o inspector |
| `editor/layout.rs` | painel direito passa a ser o inspector |
| `editor_state.rs` | `new_scene`/`open_scene` selecionam o primeiro objeto, para o inspector mostrar algo |

**MVP verificado:** cena nova → cubo selecionado → posição e cor alteradas → gravar →
reabrir → valores preservados (`an_edit_through_the_state_dirty_the_scene_and_survives_a_save`).

### Desvio registado: sem `SetPropertyCommand` nesta fase

O plano pedia um stub `SetPropertyCommand<T>` na Fase 33. Não entrou: a R6 diz que **a
partir da Fase 37** toda a edição passa pelo command system, e um stub que aplica sem
pilha de undo seria código morto a fingir de pronto. A Fase 37 introduz o `trait Command`
e a `CommandStack` e refatora o inspector — que hoje escreve o nó e marca dirty — para
esses comandos. `roughness`/`emissive` também ficam de fora: o formato e o renderer só
consomem `specular`/`shininess` (ADR-063).

### Gates da Fase 34

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — 127 testes de unidade no editor + 5 de `project_flow`
- [x] `cargo doc --workspace --no-deps`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor --example editor_project_demo` — `project=ok`
- [x] `cargo run -p giochi-editor -- --project /tmp/giochi-p34 --scene …/demo.scene --frames 90` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 34

| Ficheiro | O que faz |
|---|---|
| `project.rs` | `Project` (criar/abrir/gravar `project.toml`), `AssetKind`, `AssetEntry`, importação com nomes únicos, `scan_assets`, `validate` com avisos |
| `panels/asset_browser.rs` | filtros, listagem em snapshot, preview (imagem real / cubo wireframe / resumo da cena), `AssetDrag`, drop de textura no material |
| `editor/dialog.rs` | um diálogo para cenas, projetos e import: `OpenScene`, `SaveScene`, `OpenProject`, `NewProject`, `ImportAsset` |
| `editor/editor_state.rs` | `project`, `assets`, `create_project`/`open_project`/`import_asset`, `scenes_directory`, registo da cena ao gravar |
| `gizmos/picker.rs` | `ground_point` (raio contra o plano `y = 0`) para o drop cair sob o cursor |
| `lib.rs` | `--project DIR`, `Ctrl+I`, `apply_asset_drop` (testável sem SDL) |
| `tests/project_flow.rs` | criar → importar → gravar → reabrir, aviso de cena em falta, import sem projeto, diretório inicial dos diálogos |
| `examples/editor_project_demo.rs` | a aceitação completa contra uma pasta real; imprime `project=ok` |

### O que o plano pedia e o que foi entregue

O plano pedia "drag-and-drop de glTF pro viewport instancia na cena". Na 34 o `.gltf`/`.glb`
era **reconhecido e marcado `(no loader)`** (ADR-063) porque o loader ainda não existia; a
Fase 26.6 acrescentou-o (ADR-073), e hoje `.obj` e `.gltf`/`.glb` instanciam ambos, no chão
sob o cursor. A zona de drop de textura no material do inspector foi entregue como pedido.

O plano também pedia uma "árvore de diretórios"; a listagem é plana, com o caminho relativo
em cada linha e filtros por tipo. Uma árvore expansível para `assets/` de um jogo é
essencialmente uma pasta com três subpastas — a lista mostra a mesma informação sem estado
de expansão para manter — e a Fase 40 pode trocá-la sem tocar no `Project`.

### Gates da Fase 35a

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1100 testes**, 0 falhas; o `giochi-editor` passou a
      **167** testes de unidade (+40 dos gizmos e da interação)
- [x] `cargo test -p giochi-editor --test viewport_render` — teste de pixels novo
      `the_gizmo_reaches_the_framebuffer`
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene giochi-editor/assets/scenes/default.scene --frames 90` (x11) — 90 frames
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 35a

| Ficheiro | O que faz |
|---|---|
| `gizmos/mod.rs` | `GizmoHandle`, `GizmoGeometry` (setas de tamanho constante no ecrã via `units_per_point`), `ParentSpace`, `Drag`/`DragKind` |
| `gizmos/translate.rs` | picking do centro e das três setas, aproximação mínima raio↔eixo, plano do ecrã, `apply_offset` no espaço do pai |
| `gizmos/rotate.rs` | picking dos três anéis por distância raio↔anel, ângulo no plano do anel, `unwrap` de ±π, `apply_rotation` |
| `gizmos/paint.rs` | setas com ponta de losango, anéis de 48 segmentos, quadrado central; handle ativo em amarelo |
| `editor/viewport.rs` | `draw_with_gizmo` + `GizmoView`; `world_transform`/`draw_segment`/`project_point` públicos |
| `editor/editor_state.rs` | `drag: Option<Drag>`, `set_mode`, `gizmo_target`; `EditorMode::from_key` |
| `lib.rs` | `apply_viewport_interaction` (terminar → seguir → começar → selecionar), `begin_gizmo_drag`, `parent_space`, teclas `Q`/`W`/`E`/`R` |
| `editor/viewport.rs` (`ViewportInput`) | `pointer`/`pressed`/`released`, lidos mesmo fora do retângulo |
| `editor/layout.rs` | barra de ferramentas flutuante sobre o viewport (não gasta uma faixa que mudaria a retângulo da câmara) |

### Desvios e notas da Fase 35a

- O plano falava em "picking analítico de raio contra cilindro". As setas são testadas por
  **16 amostras** ao longo do segmento até ao pointer (`distance_ray_to_segment`) e os anéis
  por distância analítica raio↔circunferência. A 16 amostras a tolerância de 7 pontos é
  contínua na prática, e a alternativa (cilindro + tampões + cones) seria mais código para o
  mesmo resultado num alvo que não precisa de precisão sub-pixel (R7).
- O plano pedia a AABB visual e o `R` de escala na 35; ficam na **35b**, que já estava
  separada no plano.
- `Drag` guarda o `NodeTransform` inicial e **recalcula tudo a cada frame** a partir dele
  (ADR-066): um arrasto é uma alteração, não N alterações — é o que a Fase 37 vai precisar.
- Nada de undo ainda (R6, Fase 37). O `*` no título aparece **ao largar** o botão.

### Gates da Fase 35b

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1116 testes**, 0 falhas; o `giochi-editor` passou a
      **183** testes de unidade (+16 de escala, teclas e cancelamento de arrasto)
- [x] teste de **pixels** novo `the_scale_gizmo_and_the_selection_box_reach_the_framebuffer`
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene giochi-editor/assets/scenes/default.scene --frames 90` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 35b

| Ficheiro | O que faz |
|---|---|
| `gizmos/scale.rs` | fator por eixo medido a partir do agarre, fator uniforme no plano do ecrã, `MIN_FACTOR`, `apply_scale`, `factor_from` |
| `gizmos/outline.rs` | AABB tracejada da seleção (14 segmentos por aresta, alternados) |
| `gizmos/mod.rs` | `DragKind::ScaleAxis`/`ScaleUniform`, `GizmoGeometry::rotation`/`axis_dir`/`with_rotation`, `Drag::is_scale` |
| `gizmos/paint.rs` | cubos de escala virados para a câmara, cubo central |
| `editor/viewport.rs` | `draw_with_gizmo` desenha a AABB tracejada; `gizmo_geometry` roda os handles pela rotação do nó |
| `lib.rs` | arranque do arrasto de escala; o estado relata `Scale X ×1.75` (ADR-067) |
| `editor/layout.rs` | dica do `R` já não diz "não implementado"; trocar de ferramenta cancela o arrasto |

### Desvios e notas da Fase 35b

- Os handles de escala apontam para os **eixos do nó**, não do mundo (ADR-067): `scale` é uma
  propriedade do referencial do próprio objeto. A translação e a rotação continuam em eixos do
  mundo, que é a convenção de todos os pacotes.
- O plano pedia "AABB visual". A caixa é desenhada **tracejada e só com ferramenta armada**:
  o viewport já desenha uma caixa sólida em cada objeto desde a Fase 31, e repetir a mesma
  linha não diria qual objeto vai mudar.
- Não há espelhamento por arrasto (fator mínimo 0.01). Um `scale` negativo escrito no
  inspector mantém-se e é multiplicado por um arrasto uniforme.

### Gates da Fase 36

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1146 testes**, 0 falhas; o `giochi-editor` passou a
      **209** de unidade + 4 de integração
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene giochi-editor/assets/scenes/default.scene --frames 60` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 36

| Ficheiro | O que faz |
|---|---|
| `editor/node_edit.rs` | `NewNodeKind` (cube/sphere/plane/group/light/camera), `unique_name`, `create`, `duplicate` (subárvore, ids novos), `delete`, `reparent` com guarda de ciclos, `can_parent`, `depth` |
| `editor/editor_state.rs` | `create_node`, `delete_selected`, `duplicate_selected`, `reparent`, `DUPLICATE_OFFSET` |
| `panels/hierarchy.rs` | botão `+` no cabeçalho do painel, menu de contexto por linha, arrastar para mudar de pai com contorno verde/vermelho, drop no vazio para a raiz |
| `editor/layout.rs` | `Edit > Create` (submenu), `Duplicate` e `Delete` ativos conforme a seleção |
| `lib.rs` | `Del`/`Backspace` e `Ctrl+D` |
| `tests/node_editing.rs` | aceitação sem SDL: construir a árvore, editar, gravar, reabrir e validar |

### Desvios e notas da Fase 36

- O plano pedia "duplicar" sem dizer o que fazer com filhos. A cópia é **da subárvore** e a
  seleção que contém pai e filho duplica só o pai (ADR-068): duplicar ambos produziria o
  filho duas vezes.
- **Mudar de pai preserva os números locais** em vez de preservar a posição no mundo. É o que
  faz "filho" significar alguma coisa, e evita reescrever o que o utilizador escreveu no
  inspector.
- Ainda **não há undo** (R6, Fase 37): apagar é definitivo, e é por isso que o `*` do título
  já existia desde a Fase 31.

### Gates da Fase 37

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1166 testes**, 0 falhas; o `giochi-editor` passou a
      **226** de unidade + 10 de integração
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene giochi-editor/assets/scenes/default.scene --frames 60` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### Entregue na Fase 37

| Ficheiro | O que faz |
|---|---|
| `editor/command.rs` | `trait Command`, `SetNode`, `AddNode`, `AddNodes`, `RemoveNodes::capture`, `Reparent`, `CommandStack` (undo/redo, limite 256, `push_mergeable`, marcador de save) |
| `editor/editor_state.rs` | `commands`, `apply_command`/`apply_command_mergeable`, `undo`/`redo`, `undo_label`/`redo_label`; criar/apagar/duplicar/mudar de pai passam por comandos |
| `panels/inspector.rs` | uma alteração do inspector é um `SetNode` mergeable enquanto o gesto dura |
| `lib.rs` | o arrasto de gizmo empurra **um** `SetNode` ao largar; `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z` |
| `editor/layout.rs` | `Edit > Undo <ação>` / `Redo <ação>`, desativados quando não há histórico |

### Desvios e notas da Fase 37

- O plano dizia "um arrasto = um comando". Ficou **um arrasto = uma entrada na pilha**, e o
  inspector usa a mesma ideia: `DragValue` reporta alteração por frame, por isso os comandos
  do mesmo gesto (mesmo nó, mesmo rótulo, botão ainda premido ou campo com foco) são fundidos
  num só, guardando o `before` do início. Sem isso, arrastar um slider meia dúzia de frames
  exigia meia dúzia de `Ctrl+Z` (ADR-069).
- Os comandos guardam **nós inteiros** (`before`/`after`), não deltas: um delta exigiria um
  esquema para cada campo do formato e todos os chamadores já têm os dois nós na mão.
- `EditorState` deixou de ser `Clone`: a pilha tem trait objects e uma história copiada seria
  uma segunda história da mesma cena. Nada precisava da cópia.
- O "sujo" passou a ser **profundidade da pilha vs. último save**: desfazer até ao ponto de
  gravação volta a deixar a cena limpa, coisa que um booleano não sabe exprimir.

### Gates da Fase 38

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1199 testes**, 0 falhas; o `giochi-editor` passou a
      **256** de unidade + 16 de integração
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --config /tmp/giochi-p38 --scene …/default.scene --frames 60` (x11)
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`
- [x] `ci.yml` valida (parse YAML) e o passo `Editor boot` passou a usar `--config /tmp/…`

### Entregue na Fase 38

| Ficheiro | O que faz |
|---|---|
| `settings.rs` | `EditorSettings` (`recent`, `autosave_seconds`), `RecentKind`/`RecentEntry`, `config_dir`/`default_path`, carregar/gravar atómico, `remember` com dedupe e limite 10, `autosave_path` |
| `editor/autosave.rs` | `Autosave` (timer com `now` injetado), `write`, `find` (só se mais recente que a cena), `recover`, pasta `autosave/` |
| `editor/editor_state.rs` | `settings`, `settings_path`, `autosave`, `autosave_dir`, `quit_prompt`, `QuitChoice`, `answer_quit`, `tick_autosave`, `recover_autosave`, `remember`/`recent`/`clear_recent`, `load_settings`/`save_settings` |
| `editor/layout.rs` | `File > Open Recent` (cenas e projetos), `Clear Recent`, `Recover autosave`, e o modal `draw_quit_prompt` |
| `lib.rs` / `main.rs` | `--config DIR`, carga das settings no arranque, `tick_autosave` por frame, prompt desenhado sobre os painéis |
| `tests/session_flow.rs` | recentes através de reinício, crash → autosave → recuperação, autosave obsoleto não oferecido, autosave desligado, projeto na lista |

### Desvios e notas da Fase 38

- O autosave escreve um ficheiro **separado** (`.autosave`), nunca a cena: é a diferença entre
  uma rede de segurança e uma forma nova de perder trabalho (ADR-070).
- A recuperação é **oferecida, nunca automática**, e só quando o autosave é mais recente do que
  a cena.
- O `Discard` do diálogo de saída precisa de **dois cliques**: é a única ação destrutiva do
  editor.
- Os testes e o CI usam `--config` para uma pasta temporária: sem isso, um `cargo test`
  escrevia no `$XDG_CONFIG_HOME` do utilizador. `EditorState` também deixou de gravar settings
  que nunca leu.

### Gates da Fase 39

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1215 testes**, 0 falhas; o `giochi-editor` passou a
      **271** de unidade + 17 de integração
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-editor --test play_render` — a cena
      chega ao framebuffer (120 de 30000 píxeis iluminados)
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-editor -- --scene …/default.scene --frames 5 --play-frames 3` (x11)
      — o preview abriu na GPU real e devolveu `Played 3 frame(s)`
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`
- [x] `ci.yml` com o passo `Editor play preview (GL)` (`offscreen`), validado com parse YAML

### Entregue na Fase 39

| Ficheiro | O que faz |
|---|---|
| `play/plan.rs` | `MeshSpec` (chave `Eq+Hash`, milímetros), `PlayInstance`, `PlayCamera`, `PlayPlan::from_scene` com transformações de mundo, luz e câmara derivadas, `unsupported`, `bounds`, `summary` |
| `play/mod.rs` | `play(platform, scene, base, options)`: janela OpenGL própria, shader Phong, upload com dedupe, câmara orbitável, `Esc`/`✕`/`--play-frames` para terminar, `PlayStats` |
| `editor/editor_state.rs` | `request_play`/`take_play_request`, recusa com aviso quando não há cena |
| `lib.rs` / `main.rs` | `Play` no loop (bloqueia o editor e devolve o resultado à barra de estado), `F5`, `--play-frames N` |
| `editor/layout.rs` | `Play > Play F5` com a explicação na dica |
| `tests/play_render.rs` | aceitação GL offscreen: a cena do `default.scene` chega ao framebuffer |

### Desvios e notas da Fase 39

- O plano dizia "janela separada ou no viewport". Ficou **janela separada**, e não por
  preferência: uma janela não pode ter `SDL_Renderer` e contexto GL ao mesmo tempo (ADR-037,
  ADR-064). O preview é a única forma de ver materiais e luz no editor.
- **Não há simulação.** "Play" desenha a cena como está, com câmara orbitável; física e
  gameplay são do jogo (Fases 41–45). Inventar um runtime de jogo no editor seria âmbito novo.
- A conversão cena→renderer (`PlayPlan`) é **dados puros**, sem GL: é o que permitiu testar as
  regras (matrizes de mundo, câmara, luz) sem GPU — e é a peça que as Fases 41–45 vão consumir.
- Malhas iguais são **deduplicadas** por uma chave arredondada ao milímetro: dez cubos são um
  upload e dez desenhos.
- Em KMSDRM a segunda janela não existe; o erro do driver vai para a barra de estado em vez de
  um preview que não faz nada.

### Gates da Fase 40

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1216 testes**, 0 falhas; o `giochi-editor` passou a
      **272** de unidade + 17 de integração
- [x] `cargo doc --workspace --no-deps --document-private-items`
- [x] `scripts/gates.sh` completo — "All gates passed" (inclui `shellcheck scripts/*.sh`)
- [x] `scripts/package-editor.sh` — `dist/giochi-editor-0.1.0-x86_64-unknown-linux-gnu`,
      binário release construído em 2m16s
- [x] `scripts/verify-editor-package.sh` — manifest, `--version`, **0 ícones em falta**, execução
      headless dentro da pasta do pacote
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`
- [x] `ci.yml` com o passo `Editor package`, validado com parse YAML

### Entregue na Fase 40

| Ficheiro | O que faz |
|---|---|
| `scripts/package-editor.sh` | build release, pasta `dist/giochi-editor-<versão>-<target>/` com binário, assets, guia, `VERSION`, `README.txt` e `MANIFEST.txt` |
| `scripts/verify-editor-package.sh` | verifica o manifest, corre o binário **dentro** do pacote, exige 0 ícones em falta e 3 frames headless |
| `editor/icons.rs` | `default_directory` resolvido por `GIOCHI_EDITOR_ASSETS` → ao lado do executável → cwd → checkout; `resolve_assets` testável |
| `editor/layout.rs` | `Help > Keyboard Shortcuts` (tabela única `SHORTCUTS`), `Help > About` (versão do editor e do motor, pasta de settings), `Edit > Preferences` (intervalo de autosave, gravar) |
| `editor/editor_state.rs` | `show_about`, `show_shortcuts`, `show_preferences` |
| `main.rs` | `--version` (é o que dá nome à pasta do pacote), `--help` atualizado |
| `ci.yml` | passo `Editor package` (pacote + verificação) |

### Desvios e notas da Fase 40

- O pacote é uma **pasta** e não um arquivo: em GIOCHI-OS instalar é copiar para o cartão SD, e
  um `tar.gz` só acrescentaria um passo onde as coisas correm mal (ADR-072).
- `IconSet::default_directory` apontava para `CARGO_MANIFEST_DIR` — um caminho **da máquina de
  build**. Num pacote isso resolvia para nada e a árvore caía para rótulos de texto com um
  aviso por ícone; nada falhava. Passou a resolver ao lado do executável, e o verificador
  procura esses avisos, porque "arrancou" não prova nada.
- Fechadas as pendências de UI do plano: `Help` com atalhos e sobre, `Edit > Preferences` com o
  intervalo de autosave (0 desliga) e botão de gravar. `Play > Pause/Stop` ficam para o jogo
  (Fase 45), onde há algo para pausar.

## Status Stability Pack (S1–S5)

Pacote de endurecimento que fica **entre** o editor e o Racer: nenhuma feature nova, só
propriedades que o jogo precisa de não estar a depurar ao mesmo tempo que os seus próprios
bugs. A régua está em [docs/STABILITY_DOD.md](docs/STABILITY_DOD.md) (20 critérios, cada um
com comando e número), o porquê em
[docs/STABILITY_DECISIONS.md](docs/STABILITY_DECISIONS.md), e as medições em
[docs/STABILITY_METRICS.md](docs/STABILITY_METRICS.md).

| Fase | Estado | Verificado |
|---|---|---|
| S1 — DOD + infraestrutura de teste | **concluída** (2026-11-20) | 20 critérios com comando; 7 ficheiros de teste novos (26 testes, todos `#[ignore]` com a fase que os ativa); `stability.yml` com 15 passos; baseline medido em `mini_fps`, `physics_3d_demo`, `ball_balance` e no Play do editor; **zero alterações de produção** |
| S2 — física determinística + transform sync | **concluída** (2026-11-20) | `ACCUMULATOR_EPSILON` absorve o resíduo de f32 do `1/144`: **30/60/120/144/240 fps correm 600 passos em 10 s e 60 em 1 s, com desvio 0,0 a 1 s e a 10 s**, em debug e release, 100/100 corridas iguais. Testes de determinismo e de sync ativos (9 testes, já não `#[ignore]`), 2 testes de unidade novos no acumulador; Racer com a mesma assinatura de frame (10,000 s de corrida, 196 cores) |
| S3 — contrato de material + mesh collider | pendente | — |
| S4 — hot reload seguro + ciclo de vida | pendente | S1 mediu: 100 ciclos load/unload com **0 %** de delta e registos exatos; reload de shader inválido já é recusado |
| S5 — sync da C ABI + renderer (data-driven) | pendente | — |

### Gates da S1

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — **1486 testes executados**, 30
      ignorados, 0 falhas (os 29 novos estão `#[ignore]`; o outro é o mDNS, que precisa de
      multicast real)
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace --release` — 0 falhas
- [x] Os 7 ficheiros novos compilam e passam com `--ignored` **exceto** os que enunciam
      lacunas reais e de propósito: `the_accumulator_does_not_lose_a_step_to_float_residue`
      (S2), `a_corrupted_texture_keeps_the_previous_texture` e
      `ten_consecutive_failed_reloads_leave_the_renderer_usable` (S4),
      `material_contract`/`mesh_collider`/`renderer_state` (`todo!("S3")`/`todo!("S5")`)
- [x] `.github/workflows/stability.yml` — parse YAML válido; os passos verdes foram
      corridos à mão neste host (ver abaixo)
- [x] `scripts/gates.sh` completo — "All gates passed"

### Gates da S2

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — 0 falhas
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace --release` — 0 falhas
- [x] `cargo test --release -p giochi-engine-3d --features physics-3d --test physics_determinism`
      — 4/4, incluindo `the_accumulator_does_not_lose_a_step_to_float_residue`
- [x] `cargo test -p giochi-engine-3d --features physics-3d --test transform_sync` — 5/5
- [x] `cargo test -p giochi-engine-3d --features physics-3d --lib physics::` — 11/11
- [x] Regressão R7: `giochi-racer` (19 testes + 600 frames com `check-frame.py`), `mini_fps`,
      `physics_3d_demo` (posição do jogador idêntica), `ball_balance`, Play do editor
- [x] `scripts/gates.sh` completo — "All gates passed"

### O que a S1 mediu, e não só definiu

Escrever o esqueleto antes da fase seguinte pagou-se logo: quatro critérios já são
verdadeiros e ficaram provados, e um bug real apareceu.

| Critério | Resultado a 2026-11-20 |
|---|---|
| 1 — 100 ciclos load/unload | **0 %** de delta (21 152 bytes por ciclo), registos exatamente no baseline |
| 2 — determinismo | 30/60/120 fps **bit-idênticos**; 100 corridas iguais; **144 fps perde um passo** por resíduo de f32 (`144 × 1/144 = 0.99999994`) |
| 3, 4 — reload inválido | shader inválido recusado sem GL error; JSON inválido e versão futura recusados |
| 8, 9 — sync + câmara | ambas as direções no mesmo frame; câmara converge a 30 e 60 fps e chega ao mesmo ponto em 2 s |
| 5, 18 — C ABI | 10 testes de layout; `giochi.h` atualizado |
| 6 — Play do editor | `Played 3 frame(s)` com 1 mesh e 1 instância |
| 16 — três demos | 300/600 frames, exit 0, sem erro de GL |
| 7, 19 — frame time | `mini_fps` **4 draw calls** a 1.00 e a 0.75; `ball_balance` p99 **0,09 ms**, 0/300 frames acima de 20 ms |

O bug encontrado pela régua: o acumulador da física pode perder um passo de integração
conforme o framerate divide o tempo. Não aparece em repouso (10 s depois a diferença é
zero) e aparece a meio da queda (0,164 m depois de 1 s). Ficou como teste de aceitação da
S2, a falhar de propósito, em vez de uma nota de rodapé.

## Production Pack — fechada (pré-requisito das Fases 41+)

O plano do Salto B assumia a Production Pack (Fases 25–29 do plano) pronta. Depois de fechar
o editor, as pendências foram resolvidas uma a uma, antes de começar o jogo. **Está completa:**
nenhum item falta, e cada um tem ADR, testes e um exemplo executável.

| Item | Estado | Onde |
|---|---|---|
| loader glTF/GLB | **concluído** (2026-11-17) | `mesh::load_gltf`, `RenderContext3D::load_gltf_meshes`, `example gltf_viewer` — ADR-073 |
| materiais PBR-lite (emissive/metallic/roughness) | **concluído** (2026-11-17) | `render3d::Material`, `draw_mesh_material`, campos no formato de cena e no inspector — ADR-074 |
| save/load com slots | **concluído** (2026-11-17) | `save::SaveSlots`, 14 testes — ADR-077 |
| câmaras de jogo (follow/shake/cutscene) | **concluído** (2026-11-17) | `camera::{FollowCamera, ShakeCamera, CutsceneCamera, CameraDirector}`, 16 testes — ADR-076 |
| A* (pathfinding) | **concluído** (2026-11-17) | `nav::{NavGrid, GridPoint, PathOptions}`, 17 testes — ADR-075 |
| buses de áudio | **concluído** (2026-11-17) | `audio::Bus` + C ABI (`giochi_audio_set_bus_volume`/`giochi_audio_bus_volume`) |
| i18n | **concluído** (2026-11-17) | `i18n::{Translator, Catalogue, Language}` + `assets/i18n/{en,pt,es}.txt`, 17 testes — ADR-078 |

### glTF/GLB — gates

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — **1246 testes**, 0 falhas
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test gltf_loading` — 4 testes,
      incluindo upload pelo renderer real com `take_gl_error() == 0`
- [x] `cargo run -p giochi-engine-3d --example gltf_viewer -- /tmp/gltfrun/car.gltf --frames 3`
      — 2 primitivas, 24 triângulos, 3 frames, sem erro de GL
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo check -p giochi-editor --target aarch64-unknown-linux-gnu`

### glTF/GLB — entregue

| Ficheiro | O que faz |
|---|---|
| `mesh/gltf_loader.rs` | `.gltf`/`.glb`, buffers (GLB binário, `data:` URI, ficheiro ao lado), transformações de nó assadas nos vértices, materiais por primitiva, recusas por nome |
| `mesh/mod.rs` | `GltfModel`, `GltfPrimitive`, `GltfMaterial`, `GltfLoaded` |
| `render3d/renderer.rs` | `load_gltf_meshes` (uma malha por primitiva) |
| `render3d/material.rs` | `Material` PBR-lite e a conversão roughness↔shininess |
| `shaders/phong.frag` | `u_emissive` (somado) e `u_metallic` (tinge o brilho, corta o difuso) |
| `scene/mod.rs` | `MeshSource::Gltf`, `MaterialDesc::{emissive, roughness, metallic}`, `to_material` |
| `examples/gltf_viewer.rs` | carrega, enquadra pela AABB, desenha por primitiva com o material do ficheiro |
| `giochi-editor` | preview desenha glTF com os materiais do ficheiro; inspector edita emissive/roughness/metallic; drop de `.gltf` instancia |
| `tests/gltf_loading.rs` | 4 testes: `.gltf`+`.bin` de outro cwd, ficheiros inválidos, e desenho com GL |

### Um bug encontrado pelo caminho

`u_emissive` é `vec3` e estava a ser enviado com `glUniform4f`. É legal na especificação e o
radeonsi responde `GL_INVALID_OPERATION`: o frame não desenha e a única pista é
`take_gl_error()`. Os dois testes de GL passaram a exigir fila de erros vazia.

### Production Pack, segunda parte — gates

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — **1316 testes**, 0 falhas
- [x] `cargo run -p giochi-engine --example i18n_demo` — `i18n=ok` nas três línguas
- [x] `cargo run -p giochi-engine-3d --example gltf_viewer -- assets/models/car.gltf --frames 3`
- [x] **cadeia completa**: uma cena do editor com `"mesh": { "gltf": …car.gltf }` aberta com
      `--play-frames 3` desenhou 3 frames na GPU real (`1 mesh(es), 1 instance(s),
      0 unsupported`) — cena → glTF → materiais → renderer
- [x] `scripts/gen-header.sh` — cabeçalho do C ABI regenerado com as funções de bus
- [x] `cargo test -p giochi-engine-capi --test rust_ffi` — bus a fazer round-trip dentro da engine
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `ci.yml` com `Production Pack modules` e `glTF viewer (GL)`, validado com parse YAML

### Production Pack, segunda parte — entregue

| Ficheiro | O que faz |
|---|---|
| `giochi-engine/src/nav.rs` | A* em grelha, heurística octile/Manhattan, corte de esquina recusado, desempate total, `smooth` com `line_of_sight`, `from_rows` para mapas ASCII |
| `giochi-engine-3d/src/camera/mod.rs` | `FollowCamera` (lag exponencial independente do frame rate, look-ahead, `snap`), `ShakeCamera` (trauma², ruído hash determinístico), `CutsceneCamera` (keys + easing), `CameraDirector` |
| `giochi-engine/src/save.rs` | `SaveSlots` com cabeçalho versionado, payload opaco com `payload_bytes`, escrita atómica, `list`/`newest`/`first_free`/`delete_all` |
| `giochi-engine/src/i18n.rs` | `Language`, `Catalogue` (`key = value`), `Translator` (fallback, substituição de uma passagem, `missing_keys`) |
| `giochi-engine/src/audio` | `Bus` (master/sfx/music/ui), `play_sound_on`, `set_bus_volume`, `stop_bus`, tabela de buses por canal |
| `giochi-engine-capi` | `giochi_audio_set_bus_volume`, `giochi_audio_bus_volume`, cabeçalho regenerado |
| `assets/i18n/{en,pt,es}.txt` | os catalogues que o jogo usa, verificados por `tests/i18n_catalogues.rs` |
| `assets/models/car.gltf` + `.bin` | modelo de demonstração/CI, com dois materiais (pintura + farolim emissivo) |
| `giochi-engine/examples/i18n_demo.rs` | carrega as três línguas e falha se faltar uma chave |
| `giochi-engine-3d/examples/gltf_viewer.rs` | carrega um `.gltf`/`.glb`, enquadra e desenha por primitiva |
| `docs/GAME_SYSTEMS.md` | os cinco sistemas numa página, com o que cada um não faz |

### Notas da segunda parte

- O A* recusa **corte de esquina** e tem desempate **total** (`f, h, y, x`): sem isso, o mesmo
  mapa devolve caminhos diferentes em execuções diferentes (ADR-075).
- As câmaras usam `1 − e^(−k·dt)` em vez de um lerp por frame: o mesmo comportamento a 30 e a
  144 fps, e sem overshoot possível (ADR-076).
- O save guarda um **payload opaco** com o comprimento no cabeçalho: um payload que contenha
  `---` ou uma linha a parecer cabeçalho lê-se igual, e há um teste exatamente para isso
  (ADR-077).
- O i18n substitui **numa só passagem**: um valor que contenha `{x}` não é expandido outra vez,
  e o teste dos catalogues compara também os *placeholders* entre línguas (ADR-078).
- O teste de forma C (`c_shape`) ganhou uma lista de exceções explícita: estes tipos são API só
  de Rust, e o C ABI mantém a sua própria representação (número de bus, por exemplo).

### Salto B — fecho das Fases 30–40

O editor está completo para o que o plano pede: janela, viewport com câmara, hierarquia,
inspector, projeto e assets, gizmos de translação/rotação/escala, criação/remoção/duplicação/
reparenting, undo/redo, recentes, autosave e recuperação, preview com o renderer 3D real, e um
pacote que corre fora do repositório. Com a Production Pack fechada, são **1316 testes** no
workspace e todos os gates verdes.

**Production Pack completa.** Todos os itens que o plano assumia prontos (glTF/GLB, materiais
PBR-lite, save/load com slots, câmaras de jogo, A*, buses de áudio, i18n) estão implementados e
testados. Nada bloqueia as Fases 41–45.

### Próxima fase

O Salto B está fechado; a Fase 41 abriu o **Salto C** e está abaixo.

## Salto C — GIOCHI RACER (Fases 41–46)

**Pré-requisito verificado:** Fases 0–40 concluídas. O Salto C começou em **2026-11-18**,
contra a versão 0.5.1 do workspace.

| Fase | Estado | Verificado |
|---|---|---|
| 41 — Fundação: carro, pista, câmara, HUD | **concluída** (2026-11-18) | 143 testes no crate (114 de unidade + 8 do `main`, 10 de física na pista real, 9 de especificação das pistas, 2 de pixels do HUD); corrida headless de 600 frames com captura verificada; a volta completa é feita **pelo carro físico** num teste; gates completos verdes |
| 42 — 3 pistas + checkpoints + voltas | **concluída** (2026-11-20) | `track_medium.scene` (figura-8, ≈414 m, 6 checkpoints) e `track_hard.scene` (serpentina com lomba, ≈640 m, 8) geradas em `giochi-racer/scripts/generate-tracks.py`; um piloto *pure-pursuit* conduz o carro físico por uma volta completa nas **três** pistas (`tests/lap_logic.rs`: 19 s / 33 s / 76 s); corte de pista invalida a volta; overlay de resultados medido por pixels; **corrido no R35S** — ver a tabela abaixo |
| 43 — IA oponente | **concluída** (2026-11-20) | Três adversários no mesmo `Car` do jogador, grelha de quatro lugares e classificação (P2/4 + distância); linha de corrida em nós `Waypoint` gerada por `scripts/generate-waypoints.py`; `tests/waypoints.rs` (2/2) e `tests/race_field.rs` (3/3); HUD com lugar medido por pixels; corrida de 3 voltas no R35S a 59,8 fps — ver a secção [Fase 43](#fase-43--adversários-grelha-e-classificação) |
| 44 — Menus + persistência + polimento | pendente | — |
| 45 — DRS + modos Quality/Performance | pendente | — |
| 46 — Build ARM64 + GIOCHI-OS + release | pendente | — |

### Gates da Fase 41

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — **1474 testes**, 0 falhas
- [x] `cargo doc --workspace --no-deps --document-private-items` — 0 avisos
- [x] `scripts/gates.sh` completo — "All gates passed"
- [x] `cargo run -p giochi-racer -- --frames 600 --auto --quadro /tmp/race.bmp` sob
      `SDL_VIDEODRIVER=offscreen` — 600 frames, 10 s de tempo de corrida,
      `check-frame.py` verde (196 cores amostradas)
- [x] Teste manual (headless, mas com o jogo a jogar-se): o carro arranca na linha, acelera,
      trava, faz a volta — medido em `tests/physics_track.rs`, não só olhado
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-racer --test hud_pixels` — o HUD
      desenha texto e as quatro esquinas caem onde devem
- [x] **ARM64 no hardware real, dois SoCs**: R35S (Mali-G31, 640×480) e x55 (Mali-G52,
      720×1280 retrato), ambos a ~59,5 fps por KMSDRM com o **mesmo binário**, gamepad
      detetado nos dois, capturas verificadas, ecrã restaurado — ver as duas tabelas acima

### Entregue na Fase 41

Crate novo `giochi-racer` (bin + lib), membro do workspace, versão herdada:

| Ficheiro | O que faz |
|---|---|
| `src/main.rs` | janela, ciclo a 60 Hz, linha de comando (`--track`, `--laps`, `--frames`, `--auto`, `--quadro`, `--size`) |
| `src/game.rs` | `RaceGame`: pista + carro + câmara + volta + HUD, na ordem de um frame; `physics_world(&Track)` para o teste sem GL |
| `src/track/loading.rs` | `.scene` → `Track`: transformações de mundo, malhas, colisores, marcadores por nome |
| `src/track/lap.rs` | `LapTracker`: portões em ordem, volta invalidada por corte, tempos |
| `src/vehicle/car.rs` | `ArcadeModel` puro (sem GL, sem Rapier) + `Car` com corpo Rapier de rotações travadas |
| `src/vehicle/input.rs` | gamepad primeiro, teclado como recurso, zona morta de 10 % |
| `src/vehicle/camera.rs` | `ChaseCamera` dependente do rumo, com look-ahead e recuo com a velocidade |
| `src/vehicle/hud.rs` | HUD por `GlesHud`: volta, tempos, melhor volta, velocidade, mudança |
| `src/utils/procedural_car.rs` | carro low-poly gerado (caixa + cabine + 4 cilindros), sem asset |
| `src/screenshot.rs` | BMP da captura, sem dependências |
| `assets/tracks/track_easy.scene` | oval de 200 m, 10 m de largura, 4 checkpoints, barreiras seladas |
| `docs/TRACK_SPECS.md` | a convenção de nomes e as medidas da pista, para se construir outra no editor |
| `tests/physics_track.rs`, `tests/track_specs.rs`, `tests/hud_pixels.rs` | a pista e o carro medidos, não assumidos |

### Corrida no hardware real (`r35sv`, 2026-11-18)

O jogo foi construído para ARM64 e corrido no R35S, com o ecrã a sério (KMSDRM), não no
`dummy`:

| Medição | Resultado |
|---|---|
| Compilação | `giochi-racer` + dependências, `--features sdl2-system` contra o SDL2 do próprio aparelho |
| Contexto GL | `GLES 2 on Mali-G31 (Panfrost) (Mesa)`, 128 extensões, instancing `ext` |
| Gamepad | `r36s_Gamepad` detetado pelo motor; com o comando em repouso o carro fica **parado** na linha (0 km/h durante 4 s) — a zona morta de 10 % funciona no hardware |
| 600 frames | 10,12 s → **59,3 fps** (travado ao vblank de 60 Hz; KMSDRM ignora o `--size` e usa o modo do painel) |
| 1800 frames (30 s) | 30,13 s → **59,7 fps**, exit 0, sem crash |
| Custo de CPU | 600 frames: 2,49 s user + 1,05 s sys = **5,9 ms por frame** de um orçamento de 16,7 ms → **~65 % de folga** para a Fase 45 |
| Captura | 640×480, `check-frame.py` verde (159–169 cores amostradas), mesma assinatura do frame de x86_64: céu 35 %, estrada, carro vermelho, HUD nas duas esquinas |
| Ecrã devolvido | `giochi-launcher` volta a ter DRM master a cada corrida (trap remoto no dispositivo, sobrevive a uma queda de SSH) |

O teste foi feito com `giochi-racer/scripts/device-run.sh`, que liberta o console (o
launcher detém o DRM master), corre o jogo, trás a captura e **restaura o ecrã** — a mesma
sequência do `scripts/hardware-check.sh`, com o restauro dentro de um `trap` remoto.

**Achado que vai morder a Fase 46:** o binário produzido pelo `scripts/build-aarch64.sh`
normal **não corre no aparelho**. O host tem glibc 2.43 e o R35S 2.41; o linker regista as
versões da libc *do host* e o jogo morre com
`/lib64/libm.so.6: version 'GLIBC_2.43' not found`. `cargo check` e o job de cross-compile
do CI não veem isto porque não ligam contra a libc do console nem implantam. A solução — e
o procedimento completo — ficou em `docs/CROSS_COMPILE.md` §"The host's glibc is the
ceiling": construir dentro de `debian:13-slim` (glibc 2.41), que produz um binário que pede
no máximo `GLIBC_2.35`.

**Fechado a 2026-11-20**, sem hardware: `scripts/build-aarch64.sh --container` corre o mesmo
script no `debian:13-slim` (contentor autónomo, com as SDL2 `image`/`mixer`/`ttf` de ARM64
por multiarch) e qualquer build — contentor ou não — imprime o piso de glibc de cada binário
e falha quando `GIOCHI_TARGET_GLIBC` diz que o aparelho é mais antigo. Medição da mesma
fonte nos dois caminhos: host `GLIBC_2.43`, contentor **`GLIBC_2.35`** (o R35S tem 2.41).
Resta só confirmar a instalação no aparelho quando a bancada voltar.

### Segunda validação em hardware **diferente**: Powkiddy x55 (Mali-G52, 2026-11-18)

O aparelho ligado em `10.55.0.2` passou a ser um **x55** (host key nova, imagem nova), não
o R35S. O `giochi-racer` foi corrido nele com **o mesmo binário**, compilado uma vez para
`cortex-a35` — o A55 descodifica tudo o que o A35 emite.

| | R35S (RK3326) | **x55 (RK3566)** |
|---|---|---|
| CPU | Cortex-A35 (part `0xd04`) | **Cortex-A55 (part `0xd05`)** |
| GPU | Mali-G31 (Panfrost) | **Mali-G52 r1 (Panfrost)** |
| Memória | 964 MB | **1 967 MB** |
| Painel | 640×480 paisagem | **720×1280 retrato** (`fbcon=rotate:3`) |
| Gamepad | `r36s_Gamepad` | **`Giochi Gamepad`** |
| 600 frames | 59,3 fps | **58,2 fps** (300 frames) |
| 1800 frames (30 s) | 59,7 fps | **59,6 fps**, saída 0 |
| CPU por frame | 5,9 ms | **4,7 ms** (6,19+2,31 s / 1800) |
| Captura | 640×480, 159–169 cores | **720×1280, 157–171 cores** |

O `check-frame.py` passou nos dois, e o HUD caiu nos cantos certos **de um ecrã retrato**
(as duas linhas de texto em `x ≈ 18`, a velocidade em `y ≈ 1200` de 1280) sem uma linha de
código por aparelho: o layout é em percentagem da altura/largura, e a câmara deriva o
`aspect` do drawable real (ADR-035).

**Bloqueio encontrado no x55, e é do motor, não do jogo:** o painel é retrato e a consola
usa-o rodado (`fbcon=rotate:3`). O `fbcon` roda o *texto da consola*, não a saída de uma
aplicação. O launcher do GIOCHI-OS roda o próprio desenho lendo
`/sys/class/graphics/fbcon/rotate`; este motor não tem esse passo, por isso um jogo direto
por KMSDRM no x55 corre depressa e **aparece a 90°**. O `giochi-racer` não pode resolver
isto sem tocar no motor (R2) e não deve aprender nomes de aparelho; a correção é em
`giochi_engine::platform` e está descrita, com as duas opções, em
`docs/KMSDRM.md` §9. A leitura do ângulo já existe
(`giochi_engine::platform::panel_rotation`, com o mapeamento do x55 fixado por teste e o
registo do aviso no `Platform::new`); o passo de apresentação fica para a Fase 45/46.

Nota operacional que o R35S já tinha ensinado: a imagem não sobrevive a um corte de
energia — a `authorized_keys` desaparece. Reinstalada por password (`giochi-dev`, o mesmo
procedimento das sessões anteriores) e a chave pública ficou outra vez no aparelho.

### O `device-run.sh` endurecido pelo que a bancada mostrou

Três falhas reais do script, encontradas a correr nos dois aparelhos e nos dois estados do
console — não por leitura:

| O que aconteceu | O que o script fazia | O que passou a fazer |
|---|---|---|
| Trocar de aparelho no mesmo `10.55.0.2` (o gadget serve um de cada vez, e cada reflash muda a host key) | despejava o banner de *man in the middle* e o utilizador ficava a olhar para 30 linhas de SSH | **deteta** a mudança de chave e diz numa frase que é a outra unidade, com `--refresh-host-key` na linha seguinte |
| Aparelho com `/run/giochi/dev-free-console` (o supervisor deixa o launcher parado de propósito) | "restaurava" o ecrã, **re-ligando o launcher no meio de uma sessão que não era dele** | deteta o marcador, reporta `already free` e não lhe toca |
| Binário ligado no host (glibc 2.43) num console com 2.41 | implantava e o jogo morria com `version 'GLIBC_2.43' not found` | lê o piso de glibc do ELF, compara com o do aparelho e **recusa** antes de copiar |

Mais: `giochi-gamepad` passou a ser reconhecido como possível detentor do `card0` (estava
a ser ignorado), e qualquer outro processo que segure o `card0` é **reportado e não
morto** — o script só mata o que é dele.

**Bancada indisponível no fecho desta fase.** O utilizador retirou os aparelhos ("sem
equipamento disponível, só depois de correções do sistema"), com o R35S a responder na
última corrida. O que ficou feito e verificado está medido acima; o que depende de
hardware — a correção da rotação do x55, e o teste de instalação da Fase 46 — fica à
espera do equipamento.

### Gates da Fase 42

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace` — **1504 testes**, 0 falhas
- [x] `SDL_VIDEODRIVER=offscreen cargo test --workspace --release` — 0 falhas
- [x] `cargo test -p giochi-racer --test lap_logic` — 3/3: uma volta completa em cada pista
      (19 s / 33 s / 76 s) e o corte de pista invalidado
- [x] `cargo test -p giochi-racer --test track_specs` — 11/11, com as três pistas
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-racer --test results_overlay` — o
      painel de resultados medido por pixels (2/2)
- [x] `scripts/gates.sh` completo — "All gates passed"; `actionlint` limpo nos quatro workflows
- [x] **ARM64 no hardware real**: as três pistas a 59,3 fps no R35S, 5,9–6,6 ms de CPU por
      frame, capturas verificadas, ecrã devolvido

### O que a fase 42 decidiu (e porquê)

**As pistas são dados, mas foram escritas por script.** A R3 pede pistas construídas no
editor; um agente não conduz um GUI. Os três ficheiros estão no formato do editor
(`format`/`version`/`nodes`) e abrem no `giochi-editor` como qualquer outro, mas os dois
novos foram gerados por `giochi-racer/scripts/generate-tracks.py` — geometria revisível
como aritmética em vez de 40 nós de JSON à mão. O script está no repositório, com o aviso
de que fica obsoleto assim que uma pista for gravada no editor.

**A linha de corrida é dado de teste, e é o protótipo da IA.** Mirar nos gates não chega:
a reta entre dois gates atravessa o interior da curva e o carro bate na barreira todas as
vezes (medido). `tests/lap_logic.rs` segue uma polilinha com os vértices do traçado — a
mesma informação que a Fase 43 vai ler de nós `Waypoint`. O controlador é *pure-pursuit*
com recuperação: um carro encostado a uma parede não é um problema de esterço, por isso
recua e volta a tentar.

**Duas pistas foram redesenhadas pela medição, não pelo gosto.** (1) As paredes das
diagonais do figura-8 cortavam a cruzamento ao meio e fechavam a outra pista; as diagonais
ficaram sem paredes. (2) As paredes de cada segmento terminam meia largura de estrada antes
do fim, senão a barreira de uma reta cercava a entrada da curva seguinte. Nenhuma das duas
coisas se vê a olhar para o JSON; as duas apareceram a conduzir.

**O ecrã de resultados é um stub honesto.** Mostra total, melhor volta, `NEW BEST` contra o
record da sessão e as duas teclas que fazem algo (`R` recomeça na mesma pista, Start/Esc
sai). Não tem botões porque os menus são a Fase 44, e um botão que não faz nada é pior do
que uma tecla que faz.

**A melhor volta vive em memória** (`HashMap` no `main`), como o plano manda para a 42;
a 44 escreve `scores.toml`.

### Fase 42 no hardware real (`r35sv`, 2026-11-20)

O R35S voltou à bancada. Antes de qualquer trabalho novo, o binário da fase 41 + S2 foi
implantado e corrido para confirmar que a bancada e o build de contentor continuam a valer:

| Medição | Resultado |
|---|---|
| Login | a imagem perdeu a `authorized_keys` (como já documentado); chave reinstalada pela password do dev, e o `device-run.sh --refresh-host-key` **corrigido** — o `ssh-keygen -R` apagava a chave antiga e não trazia a nova, e o erro aparecia como "não consigo entrar" |
| Aparelho | `giochi-system-r35s`, 4 cores, 964 MB, painel 640×480, `fbcon rotate 0`, glibc **2.41** |
| Binário | construído no contentor (`--container`, `sdl2-system` contra o sysroot), **piso de glibc 2.35** — arranca no aparelho |
| 600 frames | 10,13 s → **59,2 fps**, GLES 2 em Mali-G31 (Panfrost), gamepad `r36s_Gamepad` detetado, 0 erros de GL |
| Captura | 640×480, `check-frame.py` verde (159 cores amostradas) |
| Consola | devolvida ao launcher no fim (trap remoto), como nas fases anteriores |

As **três** pistas da fase 42 no mesmo aparelho, 600 frames cada, `--laps 1`:

| Pista | Drawables | Portões | fps | CPU/frame (user+sys) | Captura |
|---|---:|---:|---:|---:|---|
| `OVAL EASY` | 17 | 5 | **59,3** | 5,9 ms | 156 cores |
| `FIGURE EIGHT` | 21 | 7 | **59,3** | 6,1 ms | 160 cores |
| `SERPENTINE HARD` | 34 | 9 | **59,3** | 6,6 ms | 159 cores |

A pista mais pesada custa **0,7 ms por frame** mais que a oval e continua a deixar ~60 % do
orçamento de 16,7 ms livre para a Fase 45 — o mesmo resultado do x86_64, onde a diferença é
ruído. O `device-run.sh` ganhou `--track`, sem o qual não havia como escolher pista no
aparelho.

A rotação do painel: `panel_rotation()` leu `0` neste aparelho, ou seja `PanelRotation::None`
— a correção do x55 não muda nada aqui, que é exatamente o comportamento pretendido.

### O que a fase decidiu (e porquê)

**O carro não é um corpo rígido a sério.** Um carro em Rapier precisa de raios de suspensão,
curvas de atrito e um centro de massa abaixo dos eixos; nada disso é o escopo de um arcade
low-poly. A condução é um modelo determinístico (`ArcadeModel`) e o Rapier faz o que faz bem:
manter o carro fora das paredes e no chão. As rotações do corpo estão **travadas** — é a
versão forte do "downforce para não capotar" que o plano pedia: não capota, a nenhuma
velocidade, em nenhum lancil.

**O colisor do carro não tem atrito.** O modelo é dono de cada metro por segundo. Com atrito
0,2 contra uma estrada de 0,6 havia uma segunda travagem invisível de ~5 m/s²: irrelevante
sob os 14 m/s² de aceleração e fatal sob os 7 m/s² de marcha-atrás — o carro chegava aos
120 km/h em frente e não saía do sítio a recuar. Medido com um traço do modelo, não suposto.

**A câmara é do jogo, não do motor.** O `FollowCamera` do motor coloca a lente atrás do alvo
em `+Z` **do mundo**; para um carro que pode apontar para qualquer lado isso é uma câmara
lateral. A `ChaseCamera` usa o rumo, o `blend_factor` do motor e o resto é aritmética.

**As pistas são dados.** `track_easy.scene` é um ficheiro do formato do editor, aberto pelo
editor como qualquer outro. A IA que escreveu o ficheiro não conduz o GUI; as medidas estão
em `docs/TRACK_SPECS.md` e o utilizador pode abri-lo, mexer e gravar, com os testes a medir
a pista outra vez.

**O HUD é pintado, não "layoutado".** Cada número vai para uma posição absoluta com
`Painter::text`. Duas versões com `Area`+`Layout` mediram-se contra a tela inteira e
desenharam fora dela; o teste `hud_pixels` media isto a cada passo e fica como gate.

### Desvios ao prompt mestre (registados)

| O prompt pedia | O que foi feito, e porquê |
|---|---|
| `rust-version = "1.75"`, `edition = "2021"` | edition 2021 ✓, mas `rust-version` herdada (1.88): o crate depende de `giochi-engine`, cujo piso é 1.86, e o workspace inteiro tem um só número |
| `version = "0.1.0"` | `version.workspace = true` (0.5.1). `scripts/check-version.sh` exige que todos os membros herdem; um 0.1.0 foi exactamente o bug corrigido na auditoria. A release do jogo é o **tag** da Fase 46 |
| `glam = "0.29"`, `glow = "0.14"`, `sdl2` directo | versões do workspace (`glam` 0.34) e sem `glow` nem `sdl2` directos: o motor já os expõe e o `check-features.sh` verifica o encaminhamento |
| `anyhow` no `main` | sim, `anyhow` 1.0 de volta ao workspace — agora com um consumidor real |
| Pistas construídas no editor | ver acima: os ficheiros são dados do formato do editor, medidos por testes |

### Bloqueios / pendências

- ~~Teste em hardware ARM64~~ — **feito em 2026-11-18** no `r35sv` (R35S, RK3326,
  Cortex-A35, Mali-G31/Panfrost, Buildroot 2025.02, glibc 2.41, ecrã DSI 640×480). Ver a
  tabela abaixo.
- **Rotação de painel (`x55`)**: **metade feita**. `giochi_engine::platform::panel_rotation()`
  lê `/sys/class/graphics/fbcon/rotate` e devolve a rotação que a aplicação tem de aplicar
  (`PanelRotation`, com o mapeamento do x55 fixado por teste: `3` → anti-horário); o
  `Platform::new` regista-a uma vez quando o driver é KMSDRM. Falta o passo de apresentação —
  rodar o alvo e fazer o blit (a infraestrutura do `render3d::upscale` já existe) ou usar a
  propriedade `rotation` do plano primário —, descrito em `docs/KMSDRM.md` §9. Entra na
  Fase 45/46 porque toca no motor, e a Fase 41 proíbe-o (R2).
- ~~`giochi-editor` não encaminha `sdl2-system`~~ — **resolvido**: o manifesto do editor tem
  `[features]` com `default = ["sdl2-bundled"]` e `sdl2-system` a encaminhar para
  `giochi-engine`/`giochi-engine-3d` (ambos com `default-features = false`), e o
  `scripts/check-features.sh` passou a cobrir os sete crates, não seis. É o pré-requisito do
  pacote ARM64 da Fase 46.
- **Binário ARM64 com a glibc do host** — **resolvido no build**: `scripts/build-aarch64.sh`
  ganhou `--container` (corre o mesmo script em `debian:13-slim`, glibc 2.41, com o repo
  montado só de leitura e o `target/` gravável) e todos os builds passam a imprimir o piso
  de glibc de cada binário, falhando quando `GIOCHI_TARGET_GLIBC` diz que o aparelho é mais
  antigo. O `device-run.sh` continua a recusar a implantação contra o `ldd --version` real,
  pelo que as duas pontas ficam cobertas. **Medido a 2026-11-20**: o mesmo `giochi-racer`
  que o build do host produz com piso `GLIBC_2.43` sai do contentor com **piso 2.35**; o
  contentor é autónomo (instala `gcc`/`g++` de cross e as SDL2 `image`/`mixer`/`ttf` de
  ARM64 por multiarch), não precisa de `CROSS_SYSROOT` nem de hardware. Falta correr no
  aparelho quando houver bancada.
- **Três pistas, IA, menus, DRS e pacote** são as Fases 42–46, por definição.

## Fase 43 — adversários, grelha e classificação

Três adversários que conduzem **o mesmo `Car`** que o jogador, sobre uma **linha de corrida**
guardada na cena em nós `Waypoint N`, com ritmo e faixa próprios; uma grelha de quatro
lugares; e uma classificação que o HUD mostra como lugar (`P2/4`) e distância ao da frente.

### O que a fase 43 acrescenta

| Peça | Onde | O que faz |
|---|---|---|
| `Route` | `giochi-racer/src/ai/waypoint.rs` | pura geometria: ponto de mira 10 m à frente na linha, volta fechada, e a velocidade segura **agora** dada a travagem para as curvas nos 80 m seguintes |
| `Pilot` | `giochi-racer/src/ai/pilot.rs` | o controlador sem carro: `steer = −erro × 1,8`, velocidade-alvo a cair 55 % com o erro, marcha-atrás de 2 s quando fica abaixo de 2 km/h durante 0,8 s, resgate pedido ao terceiro recuo falhado |
| `AiDriver` | `giochi-racer/src/ai/driver.rs` | um `Car` e um `Pilot`. Os adversários conduzem o mesmo corpo, os mesmos colisores e o mesmo modelo |
| `Field` | `giochi-racer/src/race/field.rs` | **a corrida sem GL**: mundo, jogador, adversários, voltas, resgates e classificação. O `RaceGame` passa a ser a camada de desenho |
| `starting_grid` / `classify` | `giochi-racer/src/race/mod.rs` | a grelha derivada da linha de partida, e a ordenação (acabados por tempo, os outros por metros percorridos) |
| linha de corrida | `scripts/generate-waypoints.py` | 6 / 9 / 16 nós, com as velocidades calculadas a partir de `CarConfig` |

### Gates da Fase 43

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` — exit 0
- [x] `cargo test --workspace` — **1543 testes**, 0 falhas
- [x] `cargo test --workspace --release` — 0 falhas
- [x] `cargo test -p giochi-racer --test waypoints` — 2/2: a linha é um ciclo, todos os
      gates estão nela, e três voltas em cada pista às velocidades do ficheiro
      (17,8 s / 38,5 s / 65,1 s por volta, desvio máximo 2,9 m da linha)
- [x] `cargo test -p giochi-racer --test race_field` — 3/3: quatro carros na grelha de cada
      pista, todos acabam, a ordem por `skill` verifica-se e a classificação é uma
      classificação; um circuito sem linha continua a ser um contra-relógio; o `restart`
      devolve o campo à grelha
- [x] `cargo test -p giochi-racer --test lap_logic` — 3/3, agora a ler a linha **do ficheiro**
      em vez de uma cópia no teste
- [x] `scripts/gates.sh` completo — "All gates passed", já com
      `generate-waypoints.py --check` a impedir que a cena divirja do gerador

### Fase 43 no hardware real (`r35sv`, 2026-11-20)

O R35S estava na bancada. Binário construído no contentor (`--container --release -p
giochi-racer`, `sdl2-system` contra o sysroot), **piso de glibc 2.35**; o aparelho tem 2.41.

| Pista | Drawables | Portões | fps | CPU/frame (user+sys) | Captura |
|---|---:|---:|---:|---:|---|
| `OVAL EASY` | 17 | 5 | **59,3** | 6,95 ms | 147 cores |
| `FIGURE EIGHT` | 21 | 7 | **59,4** | 7,32 ms | 152 cores |
| `SERPENTINE HARD` | 34 | 9 | **59,3** | 8,02 ms | 157 cores |

O mesmo aparelho, fase 42, com **um** carro: 5,9 / 6,1 / 6,6 ms. O campo de quatro custa
**1,1–1,5 ms por frame** — um adversário a mais são ~0,3 ms de física e três carros a mais
para desenhar — e continua a deixar mais de metade do orçamento de 16,7 ms para a fase 45.
Corrida completa de 3 voltas (4300 frames, 71,9 s): **59,8 fps**, exit 0, ecrã devolvido.

Duas coisas que a bancada ensinou, e que ficam registadas:

- **`build-aarch64.sh` só constrói `release` com `--release`.** Sem a flag constrói `debug`
  e a lista de "produced binaries" mostra na mesma o `release` antigo que estiver no
  `target/` — o primeiro teste desta fase correu, e passou, com o binário da fase 42. O
  `strings` do ELF a procura de uma mensagem de log nova é o que denuncia isto; a lista de
  artefactos não denuncia.
- **A captura BMP vem de cabeça para baixo** (`glReadPixels` devolve as linhas ao contrário
  e o ficheiro é escrito com altura positiva), por isso "canto superior direito" na imagem
  é o canto inferior direito do ecrã. Foi assim que uma leitura de pixels quase deu um
  falso negativo na classificação do HUD; o que resolve a dúvida é
  `tests/hud_pixels.rs`, que mede o canto com e sem campo.

O HUD com lugar e distância foi medido por pixels (`tests/hud_pixels.rs`): **0** pixels no
canto superior direito num contra-relógio, **420** com um campo de quatro.

### O que a fase 43 decidiu (e porquê)

**Um passo de física por frame, não um por carro.** `Car::step` avança o mundo Rapier. Com
quatro carros isso corria o mundo **quatro vezes por frame**: os carros saíam da grelha,
atravessavam as barreiras e ficavam na relva em cinco segundos, com a velocidade reportada a
ser um quarto da distância percorrida. Foi medido, não suposto — e não se vê no código, que
parece perfeitamente razoável. `Car::apply` passou a *propor* (modelo + corpo) e o `Field`
faz `world.step` **uma** vez depois de todos proporem. `Car::step` mantém-se para um carro.

**O controlador não tem carro.** `Pilot` recebe um `CarState` e devolve um `CarInput`. Isso
torna "o controlador vira numa curva?" uma pergunta de aritmética (`src/ai/pilot.rs`,
9 testes) e permite ao `tests/race_field.rs` conduzir o carro do jogador com o mesmo código
que conduz os adversários — um jogador que não sabe virar faria desse teste três carros numa
pista vazia, que o `tests/waypoints.rs` já cobre.

**As faixas existem por causa de uma medição.** Três adversários a mirar a mesma linha
convergem para ela e abalroam-se; o mais rápido bate na traseira do mais lento e a corrida
passa a ser uma fila. Cada carro desloca o ponto de mira **perpendicularmente à linha**
(−1,6 m / 0 m / +1,6 m), mantendo o mesmo pure-pursuit e a mesma curva que consegue ver.

**As velocidades das curvas vêm do modelo, não do gosto.** O raio que o pure-pursuit
realmente descreve numa esquina é `look_ahead / (2 sin(θ/2))`; a velocidade que o modelo
aguenta nesse raio sai de `v/ω = r` com `ω = steer_rate(1 − falloff·v/v_max)`. Dá 31 km/h
nas curvas e 100 km/h nas retas. Quando o `CarConfig` mudar, o gerador retreina as três
pistas de uma vez, e o `--check` do `scripts/gates.sh` recusa uma cena que já não seja o que
o gerador escreveria.

**A linha são 6 / 9 / 16 nós, não 250.** Uma linha amostrada em arco fica bonita e é
inutilizável: o pure-pursuit transforma um vértice numa curva de qualquer maneira (é o que
o *look-ahead* faz), e um marcador que uma pessoa vê e arrasta vale mais do que duzentos.
O plano pedia 10–20 por pista; a oval tem 6 porque tem 4 curvas.

**A classificação é aproximada e di-lo.** Um intervalo exato exigiria um tempo de passagem
por gate para cada carro; o `LapTracker` guarda um relógio, não um histórico. O progresso é
medido em metros ao longo da linha (gates passados × espaçamento médio − distância ao
próximo), o que ordena o campo corretamente e se imprime como "12 m à frente" em vez de
fingir um tempo. Empatados ficam pela ordem da grelha, para o HUD não piscar.

---

## Growth Pack (Fases 19–24)

Fases 0–18 concluídas. O Growth Pack começou em 2026-11-14.

| Fase | Estado | Verificado |
|---|---|---|
| 19 — Hot Reload | **concluída** (2026-11-14) | 31 testes de unidade em `hot_reload`, `hot_reload_render` (textura no mesmo handle, pixel a pixel), `hot_reload_3d` (shader e malha, pixel a pixel), `hot_reload_lua` (geração avança, deleção não); demo com 14 recargas aplicadas |
| 20 — Debug Tools | **concluída** (2026-11-14) | 69 testes de unidade em `devtools`, 6 de `c_shape`, `devtools_render` (consola desenha por pixels e fechada não desenha nada); `perf_regression` 0 alocações/frame com a feature compilada e a consola fechada |
| 21 — UI System | **concluída** (2026-11-14; a UI sobre 3D chegou depois, na feature `hud`) | 24 testes de unidade em `ui`, `ui_render` (desenha nos 3 temas, pixels diferentes entre temas, 0 alocações/frame sem UI); `ui_demo` roda. UI sobre 3D entregue em `giochi-engine-3d::ui::GlesHud` (`--hud` no `mini_fps`, `tests/hud_render.rs` por pixels) |
| 22 — Particles | **concluída** (2026-11-14) | 12 testes 2D, 4 em 3D e aceitação de render: 1.000 partículas 2D → 1 draw call, tint validado por pixel; demos 2D/3D e `mini_fps --particles` executados por 120 frames; gates x86_64, docs e check ARM64 aprovados |
| 23 — Animation | **concluída** (2026-11-14) | 13 testes de unidade em `animation`, `animation_render` (a câmara escolhe o frame certo do spritesheet, pixel a pixel), `perf_regression` com 256 tweens + 1 spritesheet a 0 alocações/frame; `animation_demo` em 120 frames; gates x86_64, features, docs e check ARM64 aprovados |
| 24 — Physics + C ABI | **concluída** (2026-11-14) | 9 testes de unidade em `physics` 2D + 9 em 3D, 5 de integração (`tests/physics_2d.rs`), `physics_2d_demo` 1800 frames com a torre a `0.000` de velocidade, `physics_3d_demo` 420 frames com o jogador bloqueado pela parede e apoiado no chão, `mini_fps --physics` e `platformer_2d` a chegar ao alvo; C ABI **v6** com `giochi_physics_*`, `giochi_particles_*`, `giochi_animator_*`, `giochi_console_*` e `giochi_hot_reload_*`, com testes C + Python nos dois perfis de features |
| 25 — Release 0.5.0 | **concluída** (2026-11-14) | `check-version.sh` consistente em 0.5.0 (7 referências), `cargo build --release --workspace --examples`, artefacto empacotado e `verify-release-artifact.sh` verde: binários, `giochi.h` e `libgiochi` concordam em 0.5.0, `c_smoke` reporta `abi 6, engine 0.5.0`, demo + `mini_game.lua` correm com e sem PNGs |
| 26 — Issue #8 (wire v2) | **concluída** (2026-11-15) | 43 testes do `giochi-net` (53 com `--all-features`), protocolo v2, gates completos verdes, release 0.5.1; custo medido em `docs/PERF_LOG.md` (163 ns a codificar 13 inimigos, 191 B por snapshot, `libgiochi.so` −176 B por A/B contra `f12c09b`) |
| 27 — CI de release (deps do cargo) | **concluída** (2026-11-17) | Falha reproduzida localmente com cargo 1.100.0 e corrigida por medição; 11 jobs de build cobertos; **release v0.5.1 publicada** (run 44168166501, os três jobs verdes, primeira desde 0.3.1) |
| 28 — PR #10 (`mdns-sd` 0.21) | **concluída** (2026-11-17) | API adaptada (`ResolvedService`/`ScopedIp`); 49 testes com `mdns`, 53 com `--all-features`, e o `#[ignore]` de multicast real em 0,80 s; cross-check aarch64 verde |
| 29 — PR #9 (`egui` 0.33.3) | **concluída** parcial (2026-11-17) | 0.37 recusada: MSRV 1.95 contra o piso 1.88 (ADR-061). 0.33.3 é a mais nova compatível e não precisou de código; 332 + 212 testes, demos 20/21 inalterados |

### Release 0.5.0/0.5.1 nunca publicou — `sdl2-sys` no CI (2026-11-17)

As tags foram enviadas e as quatro execuções do workflow de release falharam no passo de
build, as duas de hoje e as duas de 15/11, sempre com a mesma mensagem:

```
thread 'main' panicked at sdl2-sys-0.38.0/build.rs:478:13:
Failed to copy SDL2 dynamic library from .../out/lib/libSDL2_test.a
                                     to .../release/deps/libSDL2_test.a
```

O destino é a pista: a cópia para o diretório pai tinha acabado de ter sucesso, e só a de
`deps/` falha. O build script do `sdl2-sys` copia cada biblioteca que compilou para dois
sítios e **assume que `deps/` existe**; o `fs::copy` para um diretório inexistente falha
com ENOENT, que o script reporta como se fosse problema de biblioteca.

**Reproduzido e diagnosticado por A/B**, não por leitura:

| Passo | Resultado |
|---|---|
| `cargo +1.100.0 build --release --workspace` num `CARGO_TARGET_DIR` vazio | **exit 101**, a mensagem acima |
| o mesmo comando depois de `mkdir -p .../release/deps` | **exit 0** |
| `cargo +1.99.1` (o toolchain desta máquina) no mesmo cenário | exit 0 — a diferença é o cargo, não o código |

O cargo 1.99 criava `target/<triple>/<profile>/deps/` antecipadamente; o 1.100 deixou de o
fazer. Como todos os crates aqui ligam `sdl2-bundled` para a biblioteca core, **todo o build
num target dir frio morre** — o que um `Cargo.lock` alterado ou um runner novo produz.

O repositório já tinha metade do diagnóstico: `ci.yml` tinha um passo a criar esses
diretórios, escrito em português, com a nota de que o destino no panic é sempre o de
`deps/`. Faltava no `release.yml`, `cross-compile.yml` e `perf.yml` — exactamente os jobs
que falharam, o que explica porque é que os PRs passavam e a release não.

**Corrigido com uma definição só**, em vez da terceira cópia das mesmas linhas:
`scripts/create-cargo-deps-dirs.sh` (honra `CARGO_TARGET_DIR`) é chamado por
`gates.sh`, `check-aarch64.sh`, `build-aarch64.sh`, `ffi-smoke.sh` e pelos quatro
workflows — 11 jobs de build, verificados um a um. `rust-toolchain.toml` continua em
`stable` (fixar um compilador antigo esconderia a armadilha de quem está no actual) e os
workflows passaram a instalar por `rustup show`, que aplica o ficheiro: verificado que
instala componentes e targets em falta. ADR-060 tem a reprodução e o critério de remoção.

**Verificado depois da correção**, tudo com cargo **1.100.0** e target dir vazio:
`cargo build --release --workspace` (2m04), `--workspace --examples` (1m39),
`giochi-demo --verify`, `mini_game.lua --auto --frames 60`, e `check-aarch64.sh`. Com o
toolchain normal: `gates.sh` exit 0 e `ffi-smoke.sh` com `abi 6, engine 0.5.1`.

### Issue #8 — snapshot do `giochi-net` (2026-11-15)

O issue foi verificado linha a linha contra o código antes de ser aplicado, porque um issue
é uma afirmação como qualquer outra.

| Afirmação do issue | Verificado |
|---|---|
| `quantizar` devolvia 0 para `cm <= 0.0` | ✅ existia em `wire.rs` |
| `hp` vai como `w.u8(ini.hp.min(255) as u8)` | ✅ só o byte baixo |
| `TAM_INIMIGO = 9` | ✅ |
| `VERSAO_PROTOCOLO = 1` | ✅ |
| `snapshot_ida_e_volta` só usa coordenadas positivas e `hp < 256` | ✅ (`x: 1.0, 2.0, 3.5`; `hp: 10, 200`) |
| `aoi.rs` diz 5 bytes | ✅ |
| `docs/TRANSFERENCIA.md` §5.4 diz "hoje `1`" | ✅ |
| **"150 inimigos … 45 KB/s → 126 KB/s (passa de `DATAGRAMA_MAX`)"** | ❌ **errado** — ver abaixo |

A tabela de impacto do issue assume que 150 inimigos cabem num datagrama, o que nunca
aconteceu: o encoder trunca no teto. Medido, com cabeçalho de 9 bytes (versão 2 + tag 1 +
tick 4 + contagem 2):

| | bytes/inimigo | cabem por snapshot | pior caso por cliente |
|---|---|---|---|
| v1 | 9 | 132 | 1197 B × 15 Hz = 17,5 KB/s |
| v2 | 14 | **85** | 1199 B × 15 Hz = 17,6 KB/s |

A banda no pior caso é a mesma — o que muda é **quantos inimigos o cliente recebe**. Isso
é mais grave que o número do issue: com 150 no raio, a v1 já escondia 18 e a v2 esconde
65, sem erro nenhum. Foi o que levou a corrigir também `Host::ultimos_envios`, que
reportava o pré-truncamento (dizia 150 quando 85 saíam) — uma métrica a mentir a favor do
próprio AOI que ela existe para justificar.

Aplicado: `f32`/`u16` no fio, `TAM_INIMIGO` 14, `VERSAO_PROTOCOLO` 2, `quantizar`/
`desquantizar` removidos, `inimigos_por_datagrama()` publicado para o host contar a
verdade, testes novos (posição negativa, posição bit a bit, `hp` de 16 bits, a constante
igual ao que o codificador escreve, truncamento igual ao teto publicado, relatório do
host) e os quatro documentos corrigidos.

Um erro meu foi apanhado pelo teste que escrevi: `CABECALHO_INIMIGOS` esqueceu os 2 bytes
de versão (7 em vez de 9), e `tam_inimigo_e_o_que_o_codificador_escreve` mediu o pacote e
falhou na hora. Era exactamente o erro que já tinha produzido datagrama grande demais duas
vezes.

Release **0.5.1**: a mudança de formato do fio numa versão já publicada não pode sair com
o mesmo número.

### Auditoria pós-release (2026-11-14)

Uma passagem de auditoria sobre tudo o que as fases 19–25 produziram. Três bugs reais, e
os buracos de verificação que os deixaram passar.

| Achado | Gravidade | Correção |
|---|---|---|
| `python_smoke.py` declarava `GiochiColor` como `c_uint32` dentro de `GiochiParticleConfig`; a struct Python ficava com 64 bytes onde a biblioteca escreve 96 | **transbordo de 32 bytes** num buffer do teste | usa `GiochiColor`, afirma `sizeof == 96`, e o mesmo `assert` existe em Rust |
| `GlesHud::draw` forçava `disable(BLEND)` na saída; quem desenhasse o HUD antes das partículas ficava sem blending | partículas opacas em certas ordens de desenho | guarda e repõe blend (enable + factores), depth, culling, scissor, unidade de textura, programa e buffers |
| `mini_fps` nunca chamava `GlesHud::destroy` | programa + 2 buffers + atlas do egui por libertar | `finish` recebe o HUD, destrói-o e imprime o que libertou |
| `PresentationMode` documentado em `docs/API_GUIDE.md` e `docs/3D.md` e inexistente no código | documentação a mentir sobre a API | implementado derivado de `vsync`, mais `create_with_presentation_mode` no crate 3D |
| CI nunca compilava nem corria nenhuma feature das fases 19–24: os testes com `required-features` eram **ignorados** | seis fases sem cobertura em CI | passo com a matriz explícita + um passo que corre todos os exemplos do Growth Pack |
| `scripts/gates.sh` sem `hud`; `scripts/check-aarch64.sh` sem física nem HUD | o maior risco de cross-compile (Rapier) só era verificado à mão | ambos actualizados; o `cargo check` ARM64 com todas as features passa |
| `cargo test --workspace --all-features` falha no link (`sdl2-bundled` + `sdl2-system`) | armadilha silenciosa para quem experimenta | documentado em `CONTRIBUTING.md`, com a razão e a alternativa |
| `ARCHITECTURE.md` dizia que 3D estava fora de âmbito; `UI.md` dizia que a UI sobre 3D não existia (e tinha dois §8); `PHYSICS.md` dizia ABI 5; `PERF_LOG.md` tinha o tamanho do artefacto de antes da v6 | documentação desactualizada em cinco sítios | corrigido nos cinco, mais `IDEAS.md` e as checklists de `C_ABI_CONTRACT.md` |

O padrão nos três bugs de código é o mesmo: **cada um passava com todos os testes verdes**.
O do Python porque `lifetime` fica antes das cores; o do HUD porque ninguém desenhava nada
depois dele; o do leak porque o processo termina. Foi por isso que a correção incluiu um
teste em cada caso — `sizeof == 96`, `the_hud_puts_the_gl_state_back_the_way_it_found_it`
e a linha `hud released:` — e não só a mudança.

Gates depois da auditoria: `scripts/gates.sh` exit 0 (fmt, clippy nas duas matrizes,
testes nas duas, docs com `--document-private-items` a **zero avisos** — eram 4 —,
shellcheck, versão, header, ARM64 com todas as features, FFI smoke), `ffi-smoke.sh` verde
em `abi 6`, e o artefacto de release re-medido em **2 604 688 B / 130 símbolos**.

### Gates da Fase 25 — release 0.5.0

> **Nota posterior.** O aviso de `render3d/texture.rs` registado abaixo foi corrigido na
> auditoria de 2026-11-14, e a partir daí `cargo doc --workspace --no-deps
> --document-private-items` corre a **zero avisos**. O registo abaixo fica como estava,
> porque descreve o que se mediu em 0.5.0, não o que se mede hoje.

- [x] `scripts/check-version.sh` — 0.5.0 consistente em `Cargo.toml`, nos seis membros,
      em `docs/C_ABI_CONTRACT.md`, `docs/LUA_BINDING.md`, `README.md`, `giochi.h`,
      `CHANGELOG.md` e `Cargo.lock`
- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets --features physics-2d,physics-3d,hud,devtools,hot_reload -- -D warnings`
- [x] `cargo test --workspace` e com a matriz de features — 0 falhas
- [x] `cargo doc --workspace --no-deps` — mantém o warning pré-existente em
      `giochi-engine-3d/src/render3d/texture.rs:65`
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu`
- [x] `cargo build --release --workspace` e `--workspace --examples`
- [x] `scripts/ffi-smoke.sh` — `c_smoke` e `python_smoke` a passar com `abi 6`
- [x] `scripts/verify-release-artifact.sh` — arquivo de 19 MB verificado: `giochi-demo
      --verify`, `mini_game.lua --auto --frames 60`, `c_smoke`, header e biblioteca de
      acordo em 0.5.0, e tudo outra vez com os PNGs apagados

### Entregue na Fase 25

- Versão 0.5.0 em todo o lado: `Cargo.toml` do workspace, `VERSION_MINOR` do engine, os
  seis membros, o exemplo `0x0005_0000` no comentário do header, README, `C_ABI_CONTRACT`,
  `LUA_BINDING` e o `CHANGELOG` (a secção `[Não publicado]` passou a `[0.5.0]`).
- `/dist/` e os `giochi-engine-*.tar.gz` passam a estar no `.gitignore`: são saída do
  empacotamento, não fonte.
- O artefacto é o que o workflow de release produz, verificado localmente antes de existir
  um rascunho de release.

### Gates da Fase 24

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` (com e sem
      `physics-2d,physics-3d,devtools,hot_reload`)
- [x] `cargo test --workspace` e `--features physics-2d,physics-3d,devtools,hot_reload`
- [x] `cargo test -p giochi-engine --features physics-2d --test physics_2d` — 5 testes
- [x] `cargo test -p giochi-engine-3d --features physics-3d physics` — 8 testes
- [x] `physics_2d_demo --frames 1800 --auto` — torre estável, velocidade máxima 0.000 no
      último segundo de 30 s simulados
- [x] `physics_3d_demo --frames 420 --auto` — jogador bloqueado pela parede (x=5.18,
      parede em 5.5), `grounded=true`, 0 caixas a mover, topo da pilha em 4.49
- [x] `scripts/ffi-smoke.sh` — `c_smoke` e `python_smoke` a passar com `abi 5`, header
      regenerado e verificado
- [x] `cargo doc --workspace --no-deps` — mantém o warning pré-existente em
      `giochi-engine-3d/src/render3d/texture.rs:65`
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu --features physics-2d,physics-3d`
- [x] `cargo build --release` — `libgiochi.so` com os símbolos de física
- [x] `scripts/ffi-smoke.sh` com e sem `--features devtools,hot_reload` — `abi 6`
- [x] `mini_fps --physics --frames 400 --auto` — `grounded=true`, 4 saltos, dentro do mundo
- [x] `platformer_2d --frames 1800 --auto` — alvo alcançado
- [x] `physics_3d_demo --frames 420 --auto` — inalterado depois da correcção do filtro

### Entregue na Fase 24

- `giochi-engine/src/physics/` (`physics-2d`): `PhysicsWorld2D` com passo fixo de 60 Hz e
  acumulador limitado, `BodyDesc`/`BodyKind`/`BodyTransform`, `ColliderShape` de caixa,
  círculo e cápsula, contactos `Started`/`Stopped` e `raycast` com normal.
- `giochi-engine-3d/src/physics/` (`physics-3d`): o mesmo contrato em 3D, mais
  `create_character`/`move_character` sobre o `KinematicCharacterController` do Rapier
  (deslizar em paredes, degraus de 35 cm, colar ao chão a 30 cm).
- `examples/physics_2d_demo.rs` (torre de caixas, drag com o rato, raycast, estabilidade
  impressa por segundo) e `examples/physics_3d_demo.rs` (arena com 20 caixas e jogador em
  primeira pessoa).
- `tests/physics_2d.rs` (torre assente, passo fixo, contactos, raio na mesma frame,
  destruição a remover o collider) e 8 testes de unidade em 3D.
- **C ABI v5**: `GIOCHI_ABI_VERSION` de 4 para 5, `docs/C_ABI_CONTRACT.md` §20,
  `docs/C_ABI.md` §11b, `giochi.h` regenerado, secção de física em `c_smoke.c` e
  `python_smoke.py`. A física 2D fica sempre compilada no `libgiochi.so` porque o header é
  um contrato e não pode depender de features (ADR-057).
- `docs/PHYSICS.md` e ADR-057.

### Pendências da Fase 24 — resolvidas nesta sessão

- **`mini_fps` com física** ✅. `mini_fps --physics` (feature `physics-3d`) troca o walker
  livre por uma cápsula cinemática: paredes bloqueiam, a gravidade puxa, as 24 caixas de
  obstáculo são colliders fixos e o Space salta. O caminho por omissão não mudou, o que
  mantém comparáveis os números das fases 12–17. Corrida: 400 frames, `grounded=true`,
  4 saltos, jogador em (10.2, 2.2, −19.5) — dentro do mundo.
- **`mini_game` com física** ✅ em parte, com uma nota. `mini_game` é um *shooter* de cima
  para baixo: não tem gravidade nem chão, e reescrevê-lo como plataforma destruiria o
  exemplo e os testes dele. O critério ("plataforma com gravidade e pulo") é cumprido por
  `examples/platformer_2d.rs` (feature `physics-2d`): escada de plataformas sólidas,
  gravidade, pulo condicionado a um raio de chão, reinício com `R`. Corrida `--auto` de
  1 800 frames: 63 saltos, topo 424.6, **alvo alcançado**, termina em (788.9, 391.0).
- **ABI C das fases 19–23** ✅. `GIOCHI_ABI_VERSION 6` acrescenta as partes VI–IX:
  `giochi_particles_*` (7 símbolos + `GiochiParticleConfig`), `giochi_animator_*` (9),
  `giochi_console_*` (4) e `giochi_hot_reload_*` (4). A consola e o hot reload existem em
  qualquer build e devolvem `GIOCHI_ERROR_UNSUPPORTED` quando a feature falta — o header é
  um contrato, não pode mudar com a feature de quem compilou o `.so`. `c_smoke` e
  `python_smoke` cobrem as quatro partes, com e sem as features; os testes Python leem
  `GIOCHI_ABI_VERSION` do header em vez de repetir o número.

### Bug encontrado ao integrar a física no `mini_fps`

`PhysicsWorld3D::move_character` incluía a **própria cápsula do personagem** na consulta
do `move_shape`: cada shape cast começava por bater no personagem, e o controlador devolvia
uma translação projectada sobre a sua própria superfície. O sintoma era um walker que
derivava de lado, não atravessava uma porta e acabava por cair fora do mundo — com todos os
testes verdes, porque um deslocamento numa direcção constante esconde a deriva. A correcção
é um `QueryFilter` com `exclude_collider`, e `a_character_walks_the_distance_it_asked_for_on_open_floor`
é o teste de regressão: dez frames de 0.05 unidades têm de somar 0.5, sem deriva em z.

O `physics_3d_demo` anterior passava por sorte: empurrava sempre em +x contra uma parede,
e a projecção errada mantinha a direcção.

### Nota de âmbito

### Gates da Fase 23

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy --workspace --all-targets --features devtools,hot_reload -- -D warnings`
- [x] `cargo test --workspace` e `--features devtools,hot_reload` — 0 falhas; 13 testes de
      unidade em `animation` e `animation_render`
- [x] `perf_regression`: 256 tweens + 1 spritesheet actualizados por 120 frames a
      **0 alocações**; frame vazio continua a 254.95 µs
- [x] `cargo doc --workspace --no-deps` — mantém o warning pré-existente em
      `giochi-engine-3d/src/render3d/texture.rs:65`
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu`
- [x] `cargo run -p giochi-engine --example animation_demo -- --frames 120 --auto` em modo
      headless
- [x] `cargo build --release` sem features: `libgiochi.so` 912 888 B, 97 símbolos `giochi_*`

### Entregue na Fase 23

- `giochi-engine/src/animation/`: `Easing` (linear, ease-in, ease-out, ease-in-out),
  `Tween<T>` sobre o trait `CurveValue` que as partículas já usavam, `SpriteAnimation` com
  `PlaybackMode::{Once, Loop, PingPong}` e `AnimationStateMachine` por pares
  `(estado, evento)`.
- `SpriteAnimation::draw` desenha pela câmara e pelo batch normal de sprites; um único
  `draw_sprite_region` novo no `RenderContext` é todo o suporte de renderer que a fase
  precisou — sem passe, sem shader, sem estado novo.
- `examples/animation_demo.rs`, `docs/ANIMATION.md`, `tests/animation_render.rs` e ADR-056.
- Nenhuma flag de feature: o módulo é aritmética de CPU e não arrasta dependência, pelo que
  custa 0 bytes no binário de quem não o chama (ADR-056).

### Nota de âmbito da Fase 23

O plano pedia "animações dirigidas por IA ou por máquina de estados". O que existe é a
máquina de estados **e** os tweens; não há camada de IA nem de blending entre clips (uma
`AnimationStateMachine` devolve o estado, o jogo escolhe a animação). Blend trees, root
motion e eventos de frame ficaram de fora e não foram pedidos explicitamente — registados
aqui para o estado do plano não prometer mais do que o código faz.

### Gates da Fase 22

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` — 0 falhas; 12 testes 2D, 4 em 3D e teste de render
- [x] `cargo doc --workspace --no-deps` — concluído; mantém o warning pré-existente em
      `giochi-engine-3d/src/render3d/texture.rs:65`
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu`
- [x] Demos 2D e 3D em modo headless, `--frames 120 --auto`
- [x] `mini_fps --particles --frames 120 --auto --bench` em EGL offscreen: 1 chamada
      de partículas e nenhum erro GL

### Entregue na Fase 22

- `giochi-engine/src/particles/`: curvas tipadas, emissores 2D, presets e pool CPU
  limitado com seed determinística.
- Tint por vértice no batch 2D, sem mudar a ordem dos sprites; teste de framebuffer
  confirma 1.000 partículas da mesma textura em uma chamada e valida os pixels tintados.
- `giochi-engine-3d/src/particles/`: pool de billboards 3D, ordenação alfa e desenho
  instanciado com o fallback existente.
- Demos 2D/3D, guia `docs/PARTICLES.md` e opção `--particles` no `mini_fps` (Space ou
  emissão automática em `--auto`).

### Gates da Fase 21

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings` e `--features devtools,hot_reload`
- [x] `cargo test --workspace` e `--features devtools,hot_reload` (0 falhas)
- [x] `cargo doc --workspace --no-deps`
- [x] `cargo run -p giochi-engine --example ui_demo --features devtools -- --frames 120 --theme retro`
- [x] `perf_regression`: 0 alocações por frame com `devtools` compilada
- [x] `cargo check --target aarch64-unknown-linux-gnu --features devtools,hot_reload`
- [ ] **UI sobre 3D (HUD em `mini_fps`)** — não entregue; precisa do backend egui em GLES
      (`IDEAS.md`). `mini_fps` não foi tocado.

### Entregue na Fase 21

- `giochi-engine/src/ui/widgets.rs`: `Button`, `Slider`, `Checkbox`, `TextInput`,
  `ComboBox`, `ProgressBar`, `Image`, `Separator` e `Ui` com `vertical`/`horizontal`/`group`.
  Todos saneiam os próprios valores e terminam em `_reserved: [u32; 4]`.
- `giochi-engine/src/ui/theme.rs`: `Theme`/`ThemeKind` `dark`/`light`/`retro`, cores em
  `0xRRGGBBAA`, aplicados ao contexto por frame.
- `Scene::wants_ui`/`render_ui`; `Engine::ui_theme`/`set_ui_theme`; um único passe egui para
  consola (painel inferior) e cena (painel central).
- `examples/ui_demo.rs`, `docs/UI.md`, ADR-055, `tests/ui_render.rs`.

### Pendência da Fase 21 — resolvida

O plano pedia **"UI sobre 3D funciona (HUD em FPS)"**. Na Fase 21 ficou por fazer: os
exemplos 3D conduzem `RenderContext3D` directamente, sem `Engine`/`Scene`, e o backend dessa
fase desenha com `sdl2::render`, que o caminho 3D não usa (ADR-037).

Resolvido com `giochi-engine-3d::ui::GlesHud` (feature `hud`, ADR-059): o mesmo
`egui::Context`, um pintor GLES 2.0 próprio — um par de shaders, um VBO, um IBO e um
`glScissor` por desenho. `Mesh::split_to_u16` é obrigatório (egui emite índices `u32` e um
HUD com texto passa os 65 535 vértices) e os ponteiros de atributo são ligados a cada chunk
porque GLES 2.0 não tem VAO. O pintor repõe todo o estado que muda.

`mini_fps --hud` (feature `hud`) mostra fps, posição do olho e, com `--physics`, corpos e
`grounded`: 2 draw calls, 1 textura, sem erro GL. `tests/hud_render.rs` desenha duas frames
e exige mais de três cores não-fundo no canto superior esquerdo — um overlay que não pinta é
indistinguível de um que funciona, do lado de fora.

O HUD é **de leitura**: não traduz input. Um HUD clicável precisa do mapeamento de eventos
que vive em `giochi-engine/src/ui/egui_integration.rs`, e movê-lo para um crate partilhado é
trabalho para quando houver um consumidor que clique em algo (registado em `IDEAS.md`).

### Gates da Fase 20

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy --workspace --all-targets --features devtools,hot_reload -- -D warnings`
- [x] `cargo test --workspace` e `--features devtools,hot_reload` (0 falhas)
- [x] `cargo doc --workspace --no-deps`
- [x] `cargo build --release` sem features: `libgiochi.so` 911 032 B, 97 símbolos `giochi_*`
- [x] `cargo run -p giochi-engine --example devtools_demo --features devtools -- --frames 300`
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu --features devtools,hot_reload`
      → ok (`egui` 0.32.3 não traz dependência nativa; MSRV 1.85, abaixo do piso de 1.86)

### Entregue na Fase 20

- `giochi-engine/src/devtools/`: `console.rs` (scrollback 512, histórico 100, `Tab`,
  `Up`/`Down`), `commands.rs` (10 embutidos, `register` substitui), `debug_draw.rs`
  (2D + AABB/ray/grid 3D projetados), `overlay_extra.rs`, `mod.rs` (`DevTools`).
- `giochi-engine/src/ui/egui_integration.rs`: backend egui sobre `SDL_RenderGeometry`
  (ADR-052), tradução de eventos com flag de consumido e texturas no registry da engine.
- `Engine`: `devtools()`/`devtools_mut()`, `set_time_scale`/`time_scale`; os eventos
  consumidos pela consola não chegam ao `Input`.
- `examples/devtools_demo.rs`, `docs/DEVTOOLS.md`, ADR-052 a ADR-054.

### Defeito encontrado e corrigido

O `perf_regression` (gate da Fase 18) reprovou a primeira versão: o overlay expandido
construía as linhas extras a cada frame (9 alocações) embora o painel só atualize a 1 Hz.
Passou a receber um *builder*, chamado apenas na atualização, e `summary()` só é calculado
com a consola aberta. Voltou a 0 alocações por frame vazio.

### Gates da Fase 19

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy --workspace --all-targets --features <hot_reload em 4 crates> -- -D warnings`
- [x] `cargo test --workspace` (todas as suítes, 0 falhas)
- [x] `cargo test --workspace --features <hot_reload>` (inclui os 3 testes novos)
- [x] `cargo doc --workspace --no-deps`
- [x] `cargo build --release -p giochi-engine -p giochi-engine-3d` sem features
- [x] `libgiochi.so` release: 97 símbolos `giochi_*` exportados, mesmo conjunto da Fase 18
- [x] `cargo run -p giochi-engine --example hot_reload_demo --features hot_reload -- --frames 600`
      → `eventos: 14 | aplicados: 14 | falhas: 0 | ignorados: 0`, handles 1 e 2 do início ao fim
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu --features hot_reload,devtools...`
      → ok (`notify` 6.1.1 via `inotify` 0.9.6, sem dependência nativa; MSRV 1.60, não sobe o piso de 1.86)

### Entregue na Fase 19

- `giochi-engine/src/hot_reload/`: `watcher.rs` (notify 6 + debounce por caminho +
  canonicalização), `registry.rs` (extensão → prioridade, ordem estável),
  `mod.rs` (`HotReloader`, `HotReloadConfig`, `HotReloadEvent`, contadores, geração de
  script).
- `RenderContext::reload_texture` / `reload_texture_path` / `reload_cached_texture`;
  `TextureRegistry` lembra o arquivo de origem e troca a textura sob o mesmo handle.
- `Engine::enable_hot_reload` / `_with` / `disable` / `register_hot_reload_handler` /
  `poll_hot_reload`, chamado antes de `update` em `run_frame`.
- `giochi-engine-3d/src/hot_reload.rs`: `ShaderReloader` (shader + malha, mesmo handle);
  `Program::set_capture` / `apply_retained` preservam uniformes constantes.
- `giochi-engine-lua/src/reload.rs`: `watch_script`, `poll_script_changes`,
  `take_reload_request`; `LuaScene` para o loop quando a geração muda; `giochi-demo lua`
  reinicia a VM.
- `examples/hot_reload_demo.rs`, `docs/HOT_RELOAD.md`, ADR-047 a ADR-050.

### Defeito encontrado e corrigido

O `notify` resolve o caminho que vigia e reporta eventos **absolutos**; o filtro comparava
com o caminho relativo do chamador e nada casava — o watcher iniciava, não reportava nada e
parecia saudável. Corrigido com canonicalização na instalação e `same_file` na comparação
do reload; dois testes de regressão fixam.


## Última entrega: release 0.4.0 — rede (ABI v4), texturas e geometria própria em 3D
Data: 2026-11-13

O que 0.4.0 acrescenta, e o que foi **de fato** verificado:

| Área | Entrega | Verificado em |
|---|---|---|
| Rede | crate `giochi-net`: protocolo binário, AOI, host/cliente, transporte `laminar` opcional, descoberta mDNS opcional | x86_64: 43 testes; AArch64: `cargo check`; **R35S: `loopback_smoke`** (handshake, input, AOI, global, contadores) |
| C ABI | parte IV (`GIOCHI_ABI_VERSION 4`): 15 funções `giochi_net_*`, `GiochiNetSnapshot`/`Global`/`Input`/`Inimigo` | `c_smoke.c`, `python_smoke.py`, `rust_ffi.rs`, `ffi-smoke.sh`; **`c_smoke`/`c_smoke_3d` no R35S** |
| 3D | texturas por arquivo ou procedurais, `draw_mesh_textured` | x86_64 (`offscreen`): `textures_3d.rs`; **R35S: 2 125 cores distintas no quadro do `cube_demo --texture`** |
| 3D | geometria própria: `model_viewer` para qualquer OBJ, `giochi_mesh_create` para vértices crus | x86_64: `obj_models.rs` (torus knot de 4 680 vértices); **R35S: `model_viewer` com OBJ + textura** |
| Correções | 10 defeitos de rede/ABI e 4 de 3D encontrados em auditoria | testes de regressão dedicados, cada um falhando sem a correção |

### Validação em hardware — R35S (2026-11-13)

Aparelho: `giochi-system-r35s`, **RK3326 / Cortex-A35** (`CPU part 0xd04`), **Mali-G31
(Panfrost/Mesa)**, GLES 2.0, **640x480**, Buildroot 2024.02, glibc **2.38**, SDL2 **2.28.5**
com KMSDRM (sem `dummy` nem `offscreen` de vídeo).

```bash
# sysroot levantado do próprio aparelho (4 .so do SDL2 + headers do host + .pc mínimo)
scripts/hardware-check.sh --host root@10.55.0.2 --sysroot /tmp/r35s-sysroot \
    --frames 120 --no-default-features --features <sdl2-system em todos os crates>
```

| Check | Resultado |
|---|---|
| `giochi-demo --verify` | 110 fps, textura viva 1, áudio ativo |
| `giochi-demo --frames 120 --quadro` | 60.0 fps, quadro 640x480 capturado |
| `mini_game` (Lua) | 59.7 fps, 0 texturas vivas |
| `c_smoke` / `c_smoke_3d` | `OK (abi 4, engine 0.4.0)` / ok |
| `loopback_smoke` (rede) | handshake jogador 1, input, AOI só o inimigo no raio, global 6 B, 0 inválidos |
| `cube_demo` | GLES 2 Mali-G31, VAO sim, 0 erro de GL |
| `cube_demo --texture` | textura 64x64, **2 125 cores distintas** no quadro |
| `model_viewer` (OBJ + textura) | 120 quadros, 0 erro de GL, teardown limpo |
| `mini_fps` | `GL_EXT_instanced_arrays`, 60 fps, batching 24→1 |
| `ball_balance` | frame work p99 **4.51 ms**, 0/120 acima de 20 ms |

Console devolvido ao launcher depois de cada execução (`DRM master: giochi-launcher`).

**Duas limitações medidas no aparelho, e o que fazer com elas:**

1. **O harness do `cargo test` não roda no R35S.** O libtest referencia
   `pidfd_spawnp@GLIBC_2.39` (símbolo fraco do módulo de processo do std) e o aparelho
   tem glibc 2.38: o binário de teste nem inicia. É por isso que a validação de rede e de
   textura em hardware é feita por **exemplos** (`loopback_smoke`, `cube_demo --texture`,
   `model_viewer`), que linkam apenas o que o aparelho oferece.
2. **Não há driver `offscreen` nem `dummy` de vídeo.** Os testes de integração 3D agora
   respeitam um `SDL_VIDEODRIVER` já definido (`tests/common::set_headless_driver`), então
   a mesma suíte pode rodar num console com `SDL_VIDEODRIVER=kmsdrm`.

### Descoberta mDNS medida entre duas máquinas

Testada nos dois sentidos entre este PC e o R35S pelo cabo USB-Ethernet:

```
console anuncia  -> PC descobre:     found 10.55.0.2:47721
PC anuncia (--ip 10.55.0.1) -> console descobre: found 10.55.0.1:47800
```

A primeira tentativa **falhou no console e funcionava no PC**: `ip_anunciavel()` usava o
truque do `connect()` UDP, que devolve `ENETUNREACH` quando não há rota default — e o
aparelho não tem (`ip route` só mostra `10.55.0.0/24 dev usb0`). Corrigido com um segundo
caminho que enumera as interfaces (`if-addrs`, atrás da feature `mdns`; o build padrão
continua zero-dependência). Dois testes fixam: `interface_sem_rota_default_e_utilizavel` e
`link_local_v6_reconhece_fe80`.

O que a **imagem** precisa fornecer — com o que já entrega e o que falta — está em
[docs/REQUISITOS-IMAGEM.md](docs/REQUISITOS-IMAGEM.md). O item mais sério não é da engine:
o `udhcpd` anuncia `router 10.55.0.2` e `dns 10.55.0.2`, mas o aparelho não encaminha
(`ip_forward=0`), não tem NAT e não roda DNS — então um PC cujo único adaptador seja o
cabo perde a internet e o culpado parece ser o console.

A imagem também está em construção, e isso muda o que se pede dela: dos itens
apontados, a equipe já decidiu **adiar** os grupos de `/dev` (devtmpfs puro, sem
`mdev` nem `eudev`; e sem usuário não-root o ganho é zero) e **encaminhar** os
cabeçalhos pelo SDK, que já está configurado — falta rodar `make sdk` e publicar o
tarball. Nenhum dos dois bloqueia a engine; §1.1 de
[docs/REQUISITOS-IMAGEM.md](docs/REQUISITOS-IMAGEM.md) guarda o motivo de cada
decisão para não ser reaberto sem contexto.

### Portabilidade — o que o repositório exige de uma distribuição

Pergunta do dono do projeto: *"esta ferramenta pode ser usada por qualquer
distribuição?"* Pode, e agora há prova em vez de intenção. O workspace foi construído
dentro de contêineres limpos, contra o SDL2 da própria distribuição:

| Distribuição | Resultado |
|---|---|
| Ubuntu 26.04, x86_64 (desenvolvimento) | ok, SDL2 2.32 do sistema (2.8.8/2.8.1/2.24.0 para image/mixer/ttf) |
| **Fedora 41** (`dnf`, SDL2 do sistema, rustc 1.91) | **workspace inteiro compilou**, `--all-targets` |
| **Alpine 3.22** (`musl`, SDL2 do sistema, **rustc 1.87 empacotado**) | engine, 3D, C ABI e rede **compilam**; o crate Lua recusa com "requires rustc 1.88" — que é a mensagem certa |
| Alpine 3.21 (rustc 1.83) | parou no parse do manifesto `mlua-sys` (edition 2024) |

O que isso **não** prova: que qualquer distribuição funciona. CI roda em
`ubuntu-latest`; Fedora e Alpine foram verificações pontuais, feitas à mão. O texto do
README diz exatamente isso ("expected to work", não "proven").

Duas coisas caíram dessas medições, ambas corrigidas:

1. **O MSRV declarado era 1.82, e virou dois números medidos: 1.86 e 1.88.** `mlua`
   subiu para 0.12 e o `mlua-sys` 0.13 é manifesto edition-2024: qualquer cargo abaixo de
   1.85 nem *parseia* o manifesto. O primeiro reflexo — declarar 1.88 no workspace
   inteiro — estava errado por um detalhe que só apareceu na tentativa seguinte: o Alpine
   3.22, estável atual, traz **rustc 1.87**. Declarar 1.88 em tudo diria a um usuário
   Alpine que a engine não serve, quando só o binding Lua não serve.
   `[workspace.package] rust-version` é **default, não teto**: cada crate pode declarar o
   seu. Ficou 1.86 para engine/3D/C ABI/rede (`criterion` 0.8, dev-dependency, exige
   1.86; `glam` 0.34 exige 1.85) e 1.88 só para o Lua e o demo (ADR-046).
   Medido: `cargo +1.86.0 test` nos quatro crates passa; `cargo +1.87.0 check -p
   giochi-engine-lua` responde `mlua-sys@0.13.0 requires rustc 1.88`; no Alpine 3.22 os
   quatro compilam com o rustc da distribuição.
   **Armadilha registrada:** o clippy sugeriu `as_chunks` no workspace inteiro e a
   primeira resposta foi obedecer — mas `slice::as_chunks` só estabilizou em **1.88**, ou
   seja, a correção de estilo subiu o piso de todos os crates. O build em 1.86 pegou na
   hora (`E0658`); as conversões foram revertidas e o `clippy.toml` perdeu a chave
   `msrv`, para o clippy ler o `rust-version` de cada crate.
2. **`install-deps.sh` instalava `clang`/`libclang-dev` para um `bindgen` que nunca é
   compilado.** `sdl2-sys` 0.38 só roda bindgen com a feature `use-bindgen`, que nada
   aqui liga (`cargo tree -i bindgen` não encontra nada). Eram ~100 MB e o requisito
   mais difícil de satisfazer em musl. O script também passou a recusar com uma
   mensagem útil num sistema sem `apt`, em vez de estourar dentro do `apt-get`.

## Fase 18 — Flags ARM64 + CI de performance + C ABI v3
Fases 15–18 concluídas (performance, batching, instancing/upscaling, C ABI v3).

**Fases concluídas: 0–8 (2D), 9–14 (extensão 3D) e 15–18 (performance e ABI v3).**

## Correção 0.3.1 — feature de cross-compile inalcançável

Reportado por um consumidor: `giochi-engine-3d` declarava `giochi-engine` sem
`default-features = false`, e a união de features do cargo voltava a ligar o
`sdl2-bundled` — o padrão do core — mesmo com `--features sdl2-system`. O `sdl2-sys` dá
prioridade a `bundled`, portanto o build corria CMake e ignorava o pkg-config. O defeito
não era corrigível do lado de quem consome: o manifesto do consumidor não tem como
desligar um default que vem de uma dependência interna.

O mesmo defeito existia em `giochi-engine-capi` (o que é cross-compilado para o
consola), `giochi-engine-lua` e `giochi-demo`. Os quatro passaram a declarar
`default-features = false` e a encaminhar as duas features de SDL2 explicitamente, com
`default = ["sdl2-bundled"]` para que quem não pede nada não mude de comportamento.

O que impede a reincidência: `scripts/check-features.sh` lê a resolução real do
`cargo tree` (padrão → `bundled`; `sdl2-system` → `pkg-config`, nunca as duas) e corre
em `scripts/gates.sh` e no CI, que também compila `giochi-engine-capi` contra o SDL2 do
sistema — o caminho que nenhum build padrão executa.

## Auditoria de release 0.3.0 — dez defeitos

Pedido do utilizador: análise profunda do repositório, corrigir os erros encontrados e
publicar a release. O método foi correr o que o CI **alega** correr, e não apenas o que
compila: `cargo test --features profiling`, as variantes forçadas dos caminhos de
fallback, e cada binário de teste com inspecção dos seus "skipped".

### 1. O upscaler desligava a escrita de profundidade para sempre

`Upscaler::blit` fazia `glDepthMask(GL_FALSE)` e nunca repunha. O `glClear` do *depth
buffer* é mascarado por esse bit, portanto a partir do segundo frame com escala o depth
não era limpo nem escrito: geometria do frame anterior ocluía a cena e objectos mais
distantes desapareciam. O primeiro frame parecia correcto, que é o que tornava o bug
difícil de ver. Corrigido no `blit` e no `GlState::apply`, com um teste que desenha um
segundo frame com um cubo atrás do primeiro e **falha contra o código antigo**.

### 2. O fallback de instancing desenhava outra imagem

Num driver sem extensão de instancing, `draw_instanced` enviava `u_model` por cópia, mas
o shader instanciado não tem `u_model` de propósito: as cópias usavam valores genéricos
de atributo indefinidos e desapareciam. O fallback passou a definir as quatro colunas da
matriz nos atributos 3–6 antes de cada draw. `GIOCHI_FORCE_NO_INSTANCING=1` torna o
caminho testável; o CI compara-o com o loop de draws normais.

### 3. `last_instanced_draw_calls` mentia no fallback

Respondia 0 depois de o frame ter emitido N draws. O contador passou para o
`RenderContext3D` e é escrito nos dois caminhos.

### 4. Duplo `giochi_engine3d_destroy` era um duplo free

A verificação só recusava um ponteiro **não nulo** diferente do actual. Com o slot já
limpo, uma segunda chamada com o ponteiro obsoleto passava e reconstruía o `Box` outra
vez. Agora o ponteiro tem de ser exactamente o vivo; a segunda chamada devolve
`GIOCHI_ERROR_INVALID_HANDLE`.

### 5. `--quadro` do `mini_fps` com `--scale` capturava o canto errado

Pedia a dimensão de render (reduzida) depois de `read_pixels` já ter feito o blit do
frame completo para a janela. Passou a pedir o tamanho do drawable da janela.

### 6. Os testes GL estavam a ser saltados em silêncio

O SDL permite **um `EventPump` por processo** e o Cargo corre os testes de cada binário
em paralelo: só o primeiro teste de `context_smoke`, `instancing`, `lighting`,
`mesh_pipeline`, `static_batch` e `upscale` corria; os restantes reportavam "no GL
driver" e passavam sem executar. Os helpers passaram a deter um lock por binário e o
`rust_ffi_3d` espera pelo pump. Fazer os testes correr revelou dois bugs latentes neles
próprios — uma janela destruída antes de se ler o framebuffer (SIGSEGV) e o helper do
upscale a apresentar o frame antes de desenhar — e três limiares de pixéis errados.

### 7–10. Quatro correcções mais pequenas

- overflow de `usize` em dimensões de textura/atlas absurdas passou a devolver erro;
- um passo fixo de 1 ns (aceite antes) fazia `advance` iterar centenas de milhões de
  vezes; o mínimo passou a 1 ms (1000 Hz);
- um clique rápido podia ser invisível porque `MouseState::release` apagava a borda
  "pressed" do mesmo frame, ao contrário do teclado;
- uma textura de cor vazava quando a alocação do renderbuffer de profundidade do
  upscaler falhava.

Além disso, documentação desactualizada: o cabeçalho dizia ABI 1, o contrato dizia
`GIOCHI_ABI_VERSION (1)`, `giochi-engine-capi/Cargo.toml` dizia 2, e o demo 2D dizia que
`--quadro` capturava antes do `present`.

## Status 2D (Fases 0–8)

Todas concluídas — nenhuma regressão tolerada pelas fases 3D (regra de ouro da
extensão v2.1). Gates 2D revalidados a cada fase 3D.

## Status 3D (Fases 9–14)

- [x] Fase 9 — Bootstrap 3D: contexto GLES/EGL, clear, swap
- [x] Fase 10 — Math 3D (`Vec3`, `Quat`, `Mat4`, `Transform3D`, `Camera3D`)
- [x] Fase 11 — Pipeline de mesh + shaders
- [x] Fase 12 — Câmera com controlo + `mini_fps`
- [x] Fase 13 — Iluminação Phong
- [x] Fase 14 — C ABI 3D (v2)

## Status Performance (Fases 15–18)

- [x] Fase 15 — Profiler + Overlay (baseline x86_64: **645.5 FPS @ 1000 sprites**,
      1000 draw calls; ARM64 PX30: **59.9 FPS** limitado pelo painel, **1.761 ms** de
      `render2d` a 1000 sprites; custo do profiler ≤ **1.1 %** x86_64 e **1.94 %** no
      PX30 com a overlay visível, dentro do orçamento de 2 %)
- [x] Fase 16 — Batching 2D + Atlas (1000 sprites → **1 draw call** em todos os
      backends; `opengl` 896.9 → **4024.8 FPS** com a câmara corrigida e
      `render2d` 0.403 → **0.131 ms** na cena da fase 15; PX30 `render2d` a 20000
      sprites 28.495 → **22.853 ms**, e 10 texturas intercaladas vs atlas a 5000
      sprites 10.8 → **58.6 FPS**)
- [x] Fase 17 — Instancing 3D + Static Batching + Upscaling (mini_fps 100 cubos:
      **103 → 4 draw calls**, campo 100 → **1**; x86_64 **5.87x** de FPS e
      **12.19x** no benchmark a 100 cubos; PX30 segura 60 FPS com 2000 cubos onde o
      loop faz 21.9; upscaling a 0.75 no PX30 **+61.3 %**)
- [x] Fase 18 — Flags ARM64 + CI de performance + C ABI v3 (binário **−24.1 %** no
      x86_64 e **−31.8 %** no ARM64 com velocidade inalterada — medido, não suposto;
      `cortex-a35 +crc,+aes,+sha2` provado na linha de comando do compilador e sem SIGILL
      no PX30; gate de regressão com **0 alocações por frame** e
      `ceil(N/1024)` draw calls; `GIOCHI_ABI_VERSION 3` aditivo, com os quatro
      consumidores C/Python das versões 1 e 2 passando sem alteração)

**Próxima fase: nenhuma planeada.** A extensão de performance (fases 15–18) está
concluída. O que fica aberto, e é honesto dizê-lo:

- `GIOCHI_GL_VERSION=3` nunca foi testado no PX30 — a fase 17 mediu tudo em GLES 2.0 com
  `GL_EXT_instanced_arrays`, que é o que o driver oferece por omissão.
- O bug de overlay em `mini_fps` (o renderer 3D não tem caminho 2D para desenhar texto)
  continua aberto.
- A comparação de benchmarks no CI corre contra `main` no mesmo runner, mas nunca foi
  observada a falhar num PR real: a primeira vez que ela reprovar algo é a primeira vez
  que ela prova o que vale.


## Gates validados

Comando único: `scripts/gates.sh` (`SKIP_ARM64=1` pula o cross-check).

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo build --workspace --target x86_64-unknown-linux-gnu`
- [x] `cargo test --workspace --target x86_64-unknown-linux-gnu` — 477 testes, 0 falhas
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu`
- [x] `cargo doc --workspace --no-deps --document-private-items` (um warning pré-existente em `balance.rs`)
- [x] `scripts/gen-header.sh --check` — `giochi.h` em sincronia com o crate
- [x] `scripts/ffi-smoke.sh` — **quatro** consumidores reais: `c_smoke.c`, `python_smoke.py`,
      `c_smoke_3d.c` e `python_smoke_3d.py`, todos verdes contra o `libgiochi.so` e o
      `giochi.h` gerados (`abi 2, engine 0.2.0`)
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test context_smoke`
      — 3 testes contra GLES real (Mesa/EGL), incluindo leitura de pixel; 4 com
      `--features profiling` (contadores de mesh)
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test lighting`
      — 7 testes que leem o framebuffer e verificam a **sombra**, não a chamada

Verificações manuais da fase:

- `giochi-demo lua .../mini_game.lua --auto --frames 600`: 600 frames, 59 fps,
  **pontuação final 7**, 3 vidas, `texturas vivas: 0`.
- `... --auto --ram --lives 1 --spawn 0.3 --speed 400 --frames 300`: **fim de jogo**
  aos 68 frames, 0 vidas — o caminho de colisão e game over funciona e pára o loop.
- `... --frames 60` sem `--auto`: 0 pontos, 3 vidas, sem fugas.
- `tests/lua_smoke.rs`: percorre toda a superfície (capacidades, texturas, `destroy`,
  recolha pelo GC, `giochi.quit()`, propagação de erro, `app:step`, `arg`).
- `tests/mini_game_script.rs`: o jogo de referência pontua, termina em game over e não
  deixa texturas vivas.

## Fase 15 — Profiler + Debug Overlay
Data: 2026-11-08

**Escopo:** medir antes de otimizar. Nenhuma otimização foi feita nesta fase; o
renderer 2D continua a emitir um draw call por sprite. O que fica é o instrumento, a
overlay e a baseline que a fase 16 tem de bater.

### Entregue

- `giochi-engine/src/perf/`:
  - `frame_stats.rs` — `FrameStats` (tempos em `u64` ns, pronto para a ABI v3),
    `FrameTimeSummary` (min/max/avg/p50/p99) e `FrameCounters` (draw calls, sprites,
    meshes, vértices, bytes), todos `#[repr(C)]` com `_reserved`.
  - `profiler.rs` — `Profiler` com `begin_frame`, `begin_scope("update" | "render2d" |
    "render3d" | "audio")`, `end_scope`, `add_audio_time`, `end_frame`, `snapshot` e
    `summary`; janela de 60 amostras em `Mutex<Vec<FrameStats>>`.
  - `text.rs` — fonte bitmap 5x7 escrita no repo; sem ficheiro TTF e sem dependência.
  - `overlay.rs` — `DebugOverlay` desenhado com `sdl2::render`: uma textura
    persistente atualizada no lugar a 1 Hz (1x em painéis < 800 px), `F1` alterna,
    mostra FPS, frame, p99, CPU, draw calls, sprites, meshes, vértices, tempos por
    sistema e RSS de `/proc/self/status`.
- Feature `profiling` no core (e encaminhada em `giochi-engine-3d` e `giochi-demo`).
  Sem a feature, todos os métodos do profiler são corpos vazios inlined, os renderers
  não incrementam contadores e a overlay retorna imediatamente.
- Integração no `Engine`: scopes `update` e `render2d`, contadores antes da overlay,
  painel desenhado depois de `end_frame` (para não se contar a si próprio), `F1`,
  `frame_stats()`, `frame_time_summary()` e `is/set/toggle_overlay_visible()`.
- Contadores no `RenderContext` (2D: draw calls e sprites, incluindo `draw_rect`,
  `fill_rects`, linhas e texturas) e no `RenderContext3D` (draw calls, meshes,
  vértices e bytes), com reset em `begin_frame`/`begin_frame_stats`.
- Tempo de áudio medido pelo próprio `AudioSystem` num `Cell<u64>` (o mixer é
  emprestado diretamente à cena, não há wrapper onde cronometrar).
- `giochi-demo/examples/profiler_demo.rs` — cena de N sprites com uma textura,
  `--sprites`, `--frames`, `--width`, `--height`, `--no-overlay`, parser que rejeita
  `--frames=3oo`,
  modo interativo com `F1` e modo benchmark com uma linha legível por máquina.
  Fica em `giochi-demo` porque o comando de aceitação é
  `cargo run -p giochi-demo --example profiler_demo --features profiling` (a
  estrutura da extensão listava-o em `giochi-engine/examples`).
- `docs/PERF_LOG.md` com hardware, método, baseline e o teste de overhead.
- ADR-042 em `docs/DECISIONS.md` — overlay manual com fonte bitmap em vez de
  egui/puffin, e tempos em nanossegundos em vez de `Duration`.

### Baseline x86_64 (release, vsync off, 1280x720, mediana de 5×600 frames)

| Sprites (1 textura) | FPS | Frame avg | Frame p99 | CPU avg | Render2D avg | Draw calls |
|---|---:|---:|---:|---:|---:|---:|
| 200 | 1889.6 | 0.526 ms | 0.636 ms | 0.039 ms | 0.027 ms | 200 |
| 500 | 1073.4 | 0.925 ms | 1.079 ms | 0.078 ms | 0.065 ms | 500 |
| 1000 | 645.5 | 1.546 ms | 1.686 ms | 0.142 ms | 0.128 ms | 1000 |

Custo da feature `profiling` ligada: **≤1.1 %** (649.9 → 642.8 FPS a 1000 sprites com
a overlay escondida; 645.5 com a overlay visível, dentro do ruído). O orçamento da
extensão é 2 %.

### Baseline ARM64 (PX30, KMSDRM a 640x480, mediana de 3×600 frames)

| Sprites (1 textura) | FPS | CPU avg | Render2D avg | Draw calls |
|---|---:|---:|---:|---:|
| 200 | 60.0 | 0.762 ms | 0.547 ms | 200 |
| 500 | 60.0 | 1.203 ms | 1.004 ms | 500 |
| 1000 | 59.9 | 1.964 ms | 1.761 ms | 1000 |
| 5000 | 59.8 | 6.267 ms | 5.909 ms | 5000 |
| 10000 | 59.6 | 8.712 ms | 8.178 ms | 10000 |
| 20000 | 35.7 | 18.243 ms | 16.610 ms | 20000 |

O painel KMSDRM limita a ~60 FPS até ~10000 sprites; a fase 16 tem de mostrar o ganho
em `render2d_avg` (1000 sprites) e/ou no cenário de 20000 sprites. Overhead no PX30 a
1000 sprites: **0.56 %** do tempo de parede com a overlay escondida e **1.94 %** com a
overlay visível, medido por CPU do processo (`/usr/bin/time`), dentro dos 2 %.

### Gates da fase

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy -p giochi-engine -p giochi-engine-3d -p giochi-demo --all-targets --features profiling -- -D warnings`
- [x] `cargo build --workspace --target x86_64-unknown-linux-gnu`
- [x] `cargo build --release -p giochi-demo --example profiler_demo --features profiling`
- [x] `cargo test --workspace --target x86_64-unknown-linux-gnu` — 477 testes, 0 falhas
- [x] `cargo test -p giochi-engine --features profiling` — 190 unit + integração, 0 falhas
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --features profiling`
      — 173 unit + integração, incluindo o contador de meshes, 0 falhas
- [x] `CROSS_SYSROOT=/tmp/r35s-sysroot scripts/build-aarch64.sh --release -p giochi-demo --example profiler_demo --features profiling`
      — binário AArch64 confirmado; corrido no PX30 (ver `docs/PERF_LOG.md`)
- [x] `cargo doc --workspace --no-deps --document-private-items` — sem warnings do
      código da fase; permanece um warning pré-existente em
      `giochi-engine-3d/src/game/balance.rs` (link para `Ball::step`, privado)
- [x] `cargo check --workspace --target aarch64-unknown-linux-gnu`
- [x] `scripts/gen-header.sh --check` — `giochi.h` inalterado; a ABI v3 só chega na fase 18c
- [x] `scripts/check-version.sh`
- [x] Smoke do demo: `profiler_demo --sprites 200 --frames 120` imprime
      `draw_calls=200` e `frame_p99` não nulo.
- [x] Dois pressupostos de teste pré-existentes corrigidos, porque os gates os
      expuseram: `mesh_pipeline::release_all_leaves_nothing_behind` ainda esperava dois
      built-in shaders depois de a fase 13 acrescentar `Phong` (passa a usar
      `BuiltinShader::ALL.len()`); e `api_guide`/`engine_smoke` contavam a textura
      persistente da overlay como fuga quando a feature `profiling` está ligada (os
      testes desligam a overlay antes de contar).

### Pendências

- **ARM64 medido no PX30** (ver `docs/PERF_LOG.md`). O aparelho estava acessível por
  SSH; o launcher foi desativado e restaurado com o procedimento do
  `scripts/hardware-check.sh`, e o binário correu de `/tmp` (RAM), sem escrever no
  rootfs. Fica registado que o KMSDRM limita a ~60 FPS até ~10000 sprites: o critério
  de FPS da fase 16 no aparelho tem de usar 20000 sprites ou `render2d_avg`.
- **Overhead no cenário de stress.** Com 20000 sprites, os contadores por draw call
  custam ~5 % de CPU e a overlay visível baixa o frame rate de 39.8 para 35.7 FPS. É
  o cenário que a fase 16 elimina ao agrupar os draws; o orçamento de 2 % é medido na
  baseline de 1000 sprites.
- A overlay não aparece em `mini_fps` (o renderer 3D não tem caminho 2D para desenhar
  texto). Os contadores 3D estão medidos e expostos; a overlay 3D fica para quando
  houver um caminho de UI GLES.

## Fase 18 — Flags ARM64 + Benchmark Suite + CI de Performance + C ABI v3
Data: 2026-11-08

**Escopo:** compilar para o CPU do console, medir o custo por frame, criar um gate que
não possa falhar por ruído, e expor as estatísticas de frame ao C. A API existente não
muda (R12); a ABI C cresce de forma aditiva.

### O que o plano pedia e o que o hardware permite

Duas sugestões do plano não eram utilizáveis como escritas:

- **`-C target-cpu=native`** não pode funcionar num cross build: o cargo compila no host,
  então "native" descreve a máquina de desenvolvimento. O núcleo tem de ser nomeado, e o
  do PX30 é **Cortex-A35** (`CPU part 0xd04`), não o `cortex-a53` que o plano sugeria.
- **`+lse`** foi rejeitado. `grep Features /proc/cpuinfo` no aparelho devolve
  `fp asimd evtstrm aes pmull sha1 sha2 crc32 cpuid`: há `crc32`, `aes` e `sha2`, mas
  **não há `atomics`**. LSE é ARMv8.1 e o A35 é ARMv8.0-A, portanto `+lse` emitiria
  instruções que o núcleo não decodifica — o primeiro `Arc::clone` do primeiro frame
  seria SIGILL. `+crc`, `+aes` e `+sha2` ficam; `+lse` não, e o motivo está escrito ao lado da
  flag nos dois lugares onde ela seria adicionada.

Houve uma segunda armadilha, mais silenciosa: `.cargo/config.toml` tinha as flags e o
build continuava a sair para ARMv8-A genérico, porque `scripts/build-aarch64.sh` exporta
`RUSTFLAGS` (para o caminho de link do sysroot) e o cargo **ignora completamente** o
`rustflags` do ficheiro de configuração quando essa variável existe. Nada falhava. O
script passou a acrescentar as flags ele próprio, e o facto foi verificado com um
`RUSTC_WRAPPER` que registra a linha de comando real do compilador.

`panic = "abort"` também foi rejeitado: `docs/C_ABI_CONTRACT.md` garante que nenhum pânico
Rust cruza a fronteira (`catch_unwind` → `GIOCHI_ERROR_INTERNAL`), e `abort` destruiria
essa garantia para poupar ~5 % de tamanho.

### Resultado medido

| Medida | x86_64 | ARM64 (PX30) |
|---|---|---|
| `mini_fps` | 2 073 496 → **1 574 288 B** (−24.1 %) | 2 024 560 → **1 381 360 B** (−31.8 %) |
| `profiler_demo` | 719 648 → **487 480 B** (−32.3 %) | — |
| `giochi-demo` | 2 909 960 → **2 300 368 B** (−20.9 %) | — |
| FPS, `--instanced` 100 cubos | 15 072 → 14 884 (mediana de 5, dentro do ruído) | — |
| Frame vazio (custo do engine) | 267.9 → 262.8 µs (−1.9 %, no ruído) | — |
| FPS, `--loop --cubes 2000` | — | 21.7 → 21.6 (inalterado) |

**A conclusão da fase é tamanho, não velocidade.** No ARM64 o `strip` sozinho vale
−25.3 % e o LTO/codegen os outros 8.7 % (`.text` 1 414 302 → 1 323 066 bytes). A
velocidade não mudou em nenhuma das duas máquinas, o que é o resultado esperado: o frame
do PX30 é limitado pelo driver a escoar draw calls, não pela qualidade do código inteiro,
e `+crc`/`+aes`/`+sha2` não têm onde render — o engine não faz CRC nem criptografia.

O `strip = "symbols"` foi verificado contra a ABI C em vez de assumido: o `.symtab`
desaparece mas o `.dynsym` fica, e as 74 funções `giochi_*` continuam resolúveis
(`nm -D`).

### O gate de regressão encontrou uma alocação real

`tests/perf_regression.rs` conta alocações com um alocador global embrulhado, e falhou na
primeira execução: um frame em regime com 512 sprites batched alocava **exatamente uma vez
por frame**. A causa era `SpriteBatch::flush_runs`, que devolvia `Vec<RunView>` — um
`collect()` a cada flush, desde a fase 16. Passou a devolver um iterador, e `flush_batch`
desestrutura `self` para que o iterador sobre `batch` viva enquanto o corpo empresta
`textures` e `canvas`. O frame vazio e o de 512 sprites estão agora em 0 alocações.

O custo em tempo dessa alocação nunca foi mensurável; fica registado como o que é: uma
melhoria encontrada por um gate, não uma vitória de performance.

### CI e ABI

- `.github/workflows/perf.yml`: job bloqueante com o gate determinístico (alocações e
  draw calls, com e sem a feature `profiling`) e um job que constrói e mede `main` e o
  branch **no mesmo runner, minutos um do outro**, comparando com
  `scripts/perf-compare.py` a 10 %. Medir contra números gravados noutra máquina é como
  a CI de benchmark ganha reputação de mentir.
- `GIOCHI_ABI_VERSION 2 → 3`: `giochi_engine_frame_stats` + `GiochiFrameStats` (120
  bytes, alinhamento 8). É uma **projeção** do `FrameStats` Rust, com um `From` explícito
  que falha a compilar quando o tipo Rust ganha um campo. Aditivo: `c_smoke.c` continua a
  testar `>= 1`, e `c_smoke_3d.c`/`python_smoke_3d.py` passaram de `== 2` para `>= 2` e
  nada mais — que é precisamente a prova de compatibilidade que a fase devia dar.

Ver `docs/PERF_LOG.md` (secção "After Phase 18"), ADR-045 e
`docs/CROSS_COMPILE.md` (tabela `GIOCHI_TARGET_CPU`).

## Fase 17 — Instancing 3D + Static Batching + Upscaling
Data: 2026-11-08

**Escopo:** reduzir o custo por objeto no caminho 3D e permitir baixar a resolução de
render. A API existente não muda (R12): tudo é aditivo.

### Entregue

- `giochi-engine-3d/src/context/instancing.rs` — deteção, uma vez na criação do
  contexto, de três fornecedores: GLES 3.0 core, `GL_ANGLE_instanced_arrays` e
  `GL_EXT_instanced_arrays`. Os dois últimos carregam as entry points por
  `SDL_GL_GetProcAddress`. **A extensão que o plano nomeou (ANGLE) não existe em
  nenhuma das duas máquinas** — ambas expõem `GL_EXT_instanced_arrays`; um detetor
  escrito à letra do plano teria caído no fallback em 100 % do hardware disponível.
- `GlContext` passou a guardar `GL_EXTENSIONS` (consultada na criação, porque a string
  só é válida com o contexto corrente) e o backend de instancing já carregado.
- `render3d/instanced.rs` — `InstancedRenderer`: VBO de matrizes por instância,
  reempacotadas a cada draw (o `Mat4` tem 80 bytes e o driver quer 64; um `cast` leria
  cada instância no offset errado e desenhava lixo em vez de falhar).
- `RenderContext3D::draw_instanced(mesh, shader, &[Mat4], camera, cor) -> Result3D<u32>`
  devolve o **número de draw calls emitidas** (1 com extensão, N sem, 0 vazio), para que
  o fallback seja medível em vez de inferido pelo FPS.
- `shaders/instanced.vert` + `BuiltinShader::Instanced`, com o **mesmo** `phong.frag`
  para que as duas pernas do benchmark desenhem a mesma imagem. A matriz vem em quatro
  `vec4` (slots 3..6), coluna-maior; o caminho instanciado não usa VAO, porque
  `glVertexAttribDivisor` é estado do VAO e contaminaria o próximo draw normal da mesh.
- `mesh/static_batch.rs` — `StaticBatchBuilder`/`StaticBatch`: transforma os vértices no
  CPU, concatena VBO+EBO e devolve uma mesh normal no registry. Normais passam por
  `normal_matrix` e são renormalizadas.
- `render3d/upscale.rs` — `Upscaler`: FBO com cor + profundidade `DEPTH_COMPONENT16`,
  upscale bilinear num quad full-screen. `RenderContext3D::set_render_scale(Option<f32>)`,
  `render_scale()`, `render_size()`; `drawable_size()` reporta o tamanho **baixo** para a
  câmara acertar o aspeto; `read_pixels` corre o upscale primeiro. `MIN_SCALE = 0.25`,
  `MAX_SCALE = 1.0`, e `1.0` é tratado como "sem upscale".
- `mini_fps`: cenário estático em dois batches (48 meshes → 2 draws, um por material),
  campo de 100 cubos instanciados (F2 alterna com o loop, `--cubes N` muda o tamanho),
  escala de render (F3 cicla 100/75/50 %, `--scale N`), `--bench` imprime uma linha
  legível por máquina e `--width/--height`.
- `benches/meshes_3d.rs` — 1/10/100/1000 cubos instanciados vs loop e 50 tiles estáticos
  com vs sem batch, uma frame completa por iteração.
- `tests/instancing.rs` (6), `tests/static_batch.rs` (3), `tests/upscale.rs` (5) — todos
  ao nível do framebuffer.
- ADR-044; `docs/PERF_LOG.md` com a secção "After Phase 17"; `docs/3D.md` §6.1
  "Upscaling".

### Resultados (detalhe e método em `docs/PERF_LOG.md`)

| | Antes | Depois | Ganho |
|---|---:|---:|---:|
| mini_fps draw calls (100 cubos + cenário) | 103 | **4** | 25.8x menos chamadas |
| mini_fps campo instanciado | 100 | **1** | — |
| x86_64 mini_fps, 100 cubos | 4391.7 FPS | **25776.0 FPS** | **5.87x** |
| criterion, 100 cubos | 109.81 µs | 9.01 µs | **12.19x** |
| criterion, 1000 cubos | 1023.5 µs | 57.07 µs | **17.94x** |
| criterion, 50 tiles estáticos | 65.08 µs | 9.73 µs | **6.69x** |
| PX30, 2000 cubos | 21.9 FPS (loop) | 59.0 FPS (instanciado) | capacidade |
| PX30, upscale 0.75 a 5000 cubos | 30.0 FPS | **48.4 FPS** | **+61.3 %** |

### O que falhou e ficou registado

O **upscaling não ajuda no x86_64**: 25776 → 18156 FPS a 75 % (−29.6 %). A frame a
25 000 FPS é limitada pela submissão, não pelo preenchimento, portanto um segundo
render target mais um blit é custo puro. Medido também a 2560x1440 (20995 → 14932) para
descartar a resolução como explicação. É o oposto do PX30, onde a mesma otimização dá
+61 % por a frame ser *fill-bound*. Está no `PERF_LOG` em vez de escondido.

### Gates da fase

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy -p giochi-engine -p giochi-engine-3d -p giochi-demo --all-targets --features profiling -- -D warnings`
- [x] `scripts/gates.sh`
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test instancing` — 6 testes
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test static_batch` — 3 testes
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test upscale` — 5 testes
- [x] `cargo bench -p giochi-engine-3d --no-run` e `-- --quick`
- [x] `CROSS_SYSROOT=/tmp/r35s-sysroot scripts/build-aarch64.sh --release -p giochi-engine-3d --example mini_fps`
      — corrido no PX30
- [x] `scripts/gen-header.sh --check` — `giochi.h` inalterado; a ABI v3 só chega na fase 18c

## Fase 16 — Batching 2D + Atlas
Data: 2026-11-08

**Escopo:** reduzir N `SDL_RenderCopy` por frame a poucos `SDL_RenderGeometry`. A API
pública não muda (R12): `draw_texture` mantém a assinatura e passa a agrupar.

### Entregue

- `giochi-engine/src/render/batch.rs` — `SpriteBatch`/`SpriteBatchConfig`. Agrupa
  quads em **runs consecutivos com a mesma textura** e emite uma chamada por run, por
  ordem de submissão. Não reordena: o renderer 2D do SDL não tem z-buffer, portanto
  ordenar por textura mudaria o resultado visual de sprites sobrepostos. Índices são
  **relativos ao run** (o SDL valida-os contra a fatia de vértices que recebe — índices
  absolutos faziam todos os runs depois do primeiro falhar). Um run de um único quad
  é desenhado com `RenderCopy`, não com geometria: não há nada para juntar e a cópia é
  mais barata. `DEFAULT_MAX_SPRITES = 1024`, escolhido por medição (ver abaixo).
- `giochi-engine/src/render/atlas.rs` — `TextureAtlas`/`AtlasRegion`: empacotador de
  prateleiras com 1 px de padding, ordenado por altura, dimensões potência de dois,
  limite `ATLAS_MAX_SIZE = 4096`. `from_images` (paths) e `from_rgba_images` (buffers
  em memória) partilham o empacotador, as regras de padding e a verificação de nomes
  duplicados.
- `RenderContext`: `draw_texture` enfileira; `flush_batch`, `draw_texture_immediate`,
  `sprite_batch`, `set_batch_config`, `load_atlas`. `flush_batch` é chamado por
  `present`, `read_pixels` (que passou a `&mut self`), `clear`, todas as primitivas não
  agrupadas, `destroy_texture`, `clear_resource_cache`, `set_batch_config` e pelo
  `Engine` no fim do scope `render2d` — nenhum método público pode ser observado com
  trabalho em fila. Corte por visibilidade aplicado antes de enfileirar.
- `FrameCounters::record_queued_sprite`/`record_draw_calls`, para a overlay contar
  sprites enfileirados e chamadas realmente emitidas.
- `giochi-engine/tests/render_batching.rs` — 1000 sprites → 1 chamada, pixels
  idênticos ao caminho imediato, ordem preservada, corte, flush automático no limite,
  atlas de ficheiro e atlas em memória → 1 chamada, sem fugas de textura.
- `giochi-engine/benches/sprites_2d.rs` — criterion, cenários `same_texture`,
  `same_texture_unbatched`, `ten_textures_grouped`, `ten_textures_interleaved`, `atlas`.
- `profiler_demo`: `--textures N`, `--use-atlas`, `--immediate`, `--centred-camera`,
  `--sprite-size`, `--batch-max`, e a linha de saída passou a incluir
  `renderer=`/`accelerated=`.
- ADR-043 em `docs/DECISIONS.md`; `docs/PERF_LOG.md` com a secção "After Phase 16".

### Resultados (detalhe e método em `docs/PERF_LOG.md`)

| | Draw calls | Antes | Depois | Ganho |
|---|---:|---:|---:|---:|
| x86_64 `opengl`, cena da fase 15, 1000 sprites | 1 | 2390.8 FPS | 6765.5 FPS | 2.83x |
| x86_64 `opengl`, `render2d` a 1000 sprites | 1 | 0.403 ms | 0.131 ms | **3.08x** |
| x86_64 `opengl`, campo inteiro, 1000 sprites | 1 | 896.9 FPS | 4024.8 FPS | 4.49x |
| criterion, 1000 sprites, 8x8 | 1 | 737 µs | 191 µs | 3.86x |
| PX30, 20000 sprites, 1 textura | 20 | 28.495 ms | 22.853 ms | −19.8 % |
| PX30, 5000 sprites, 10 texturas → atlas | 1 | 10.8 FPS | 58.6 FPS | **5.4x** |

Duas correções de cena que os números expuseram, e que ficam no demo:

1. O demo colocava os sprites em `0..width` com a câmara por omissão, que centra a
   origem do mundo no viewport — três quartos do campo ficavam fora do ecrã. O
   `--centred-camera` reproduz essa cena para comparar com a baseline da fase 15; o
   modo por omissão passa a fixar a câmara e a medir o campo inteiro.
2. A 24x24 a cena é *fill-bound*: 1000 sprites cobrem 576 000 pixels. Nenhum backend
   mostra ganho de FPS nessa configuração. `--sprite-size` e o cenário de 10 texturas
   contra atlas existem para medir onde as chamadas são de facto o gargalo.

### Regressão registada

No renderer `software` do SDL, com o campo inteiro, o agrupamento é **−3.1 %** a 1000
sprites e −8.3 % a 5000: nesse backend `RenderCopy` é um blit rápido escrito à mão e
`SDL_RenderGeometry` é um rasterizador de triângulos com interpolação por pixel. Está
dentro do limite de 10 %, a causa está nomeada no `PERF_LOG` e um host nesse backend
pode usar `set_batch_config(SpriteBatchConfig::new(_, 1))` ou `draw_texture_immediate`.
Na cena da fase 15 (a que a baseline registou) o mesmo backend **melhora 6.5 %**.

### Gates da fase

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo clippy -p giochi-engine -p giochi-engine-3d -p giochi-demo --all-targets --features profiling -- -D warnings`
- [x] `cargo test --workspace` — ver `scripts/gates.sh`
- [x] `cargo test -p giochi-engine --lib render::batch` — 17 testes
- [x] `cargo test -p giochi-engine --lib render::atlas` — 10 testes
- [x] `SDL_VIDEODRIVER=dummy cargo test -p giochi-engine --test render_batching`
- [x] `SDL_VIDEODRIVER=dummy cargo test -p giochi-demo --example profiler_demo --features profiling` — 9 testes do parser e da linha de saída
- [x] `cargo bench -p giochi-engine --bench sprites_2d --no-run` e `-- --quick`
- [x] `CROSS_SYSROOT=/tmp/r35s-sysroot scripts/build-aarch64.sh --release -p giochi-demo --example profiler_demo --features profiling` — corrido no PX30
- [x] `SDL_VIDEODRIVER=offscreen cargo test -p giochi-engine-3d --test context_smoke`

## Sexta auditoria — os binários 2D tratavam um limite de frames mal escrito como "sem limite"
Data: 2026-11-08

Sexta passagem, sobre a superfície de linha de comando dos binários 2D publicados.

A segunda auditoria tinha corrigido isto nos **três exemplos 3D**: flags desconhecidas
eram ignoradas e um número inválido virava `None`, portanto `--frames=3oo` produzia uma
execução automática que nunca termina — num CI um timeout, num console um ecrã preto sem
mensagem. Os binários 2D tinham ficado com o parser antigo:

* `giochi-demo` — o binário que a release publica e que o aparelho executa;
* `mini_game` — o jogo de referência que todos os scripts de validação conduzem;
* `audio_test`, `input_test`, `moving_sprite`, `hello_rect`.

Os cinco passam a rejeitar flags desconhecidas, valor ausente e valor não numérico,
nomeando o flag e o valor. `giochi-demo --frames=3oo` agora imprime
`erro: --frames expects a number, got '3oo'` e sai com 1; antes arrancava um loop sem
limite. O parser do demo foi separado num `parse_from` testável com sete testes,
incluindo o caso `3oo` e a regra de que tudo depois de `lua` pertence ao script e nunca
é validado como flags do engine.

## Quinta auditoria — dois estados que um panic deixava presos, e uma leitura que podia paniquear
Data: 2026-11-08

Quinta passagem, desta vez sobre o ciclo de vida dos scenes na fronteira C e sobre o
carregador de assets. Cada correcção foi provada ao contrário, como nas passagens
anteriores.

### 1. Um panic dentro de `giochi_engine_run_scene` deixava o handle preso para sempre

O `guard` da fronteira converte um panic em `GIOCHI_ERROR_INTERNAL` — correcto. O que
estava errado era **tudo depois**:

* a marca `running` do scene era limpa por uma linha que só se alcançava no caminho sem
  panic. O unwind saltava por cima dela, e o handle passava a recusar
  `giochi_scene_destroy` («cannot destroy a scene while run_scene is running it») e
  qualquer segundo run («already running») — **para sempre**, porque nenhuma função
  reinicia o registo;
* `run_loop` esvaziava a pilha e entregava os `on_exit` adiados em linhas *depois* do
  run. O unwind saltava por cima delas também: o adaptador ficava na pilha com
  `on_stack == 1` e o `on_exit` nunca era entregue.

É a mesma classe de bug do `RUN_IN_PROGRESS` da segunda auditoria, corrigido com um
guard `Drop` pela mesma razão. Correcção: uma `RunningGuard` que limpa a marca em
qualquer caminho de saída, e um `catch_panic` interno ao `run_loop` que esvazia a pilha
e entrega os exits **antes** de gravar a mensagem de erro — a mensagem fica para depois
porque o `on_exit` do utilizador pode chamar funções `giochi_*`, e cada uma limpa o erro
à entrada.

Dois testes: um prova que o `Drop` limpa a marca; o outro constrói um engine, empilha um
adaptador, panica dentro do `run_loop` e afirma `INTERNAL`, pilha vazia, `on_exit`
entregue uma vez e o handle destrutível. Contra o código antigo o teste do `run_loop`
falha (o panic escapa).

Nota sobre o que **não** é alcançável: um panic *dentro de um callback C* não chega ao
`guard` — desde Rust 1.81 um panic num `extern "C" fn` é um abort do processo, por
definição da linguagem. A protecção cobre panics internos do engine, que é exactamente
o que o `guard` existe para conter.

### 2. Um asset que mudasse de tamanho entre o `stat` e o `read` fazia panic

`read_asset` fazia `fs::read` depois de `asset_size` e copiava com
`buffer[..bytes.len()]` sem verificar. Um ficheiro que **crescesse** entre as duas
syscalls — o buffer do chamador foi dimensionado pelo `stat` obsoleto — produzia
`range end index N out of range for slice of length M`, um panic em código seguro,
alcançável de C (`giochi_asset_read`) e do host Lua.

O próprio módulo reconhecia a corrida no `read_asset_vec` — mas com um `debug_assert`
que a release, a build que é publicada, compila fora.

Correcção: a cópia passou a um helper que verifica o tamanho lido contra o tamanho
estatado e devolve `GIOCHI_ERROR_ASSET` («changed size between stat and read») em vez de
panicar; o `read_asset_vec` ganhou o mesmo erro real. O panic antigo foi demonstrado com
as linhas exactas do código antigo antes de ficar.

## Quarta auditoria — seis defeitos de código e um teste frágil
Data: 2026-11-08

Quarta passagem. As três anteriores leram o ciclo de vida dos recursos, a validação da
fronteira C e a concordância contrato/header. Esta abriu o que nunca tinha sido aberto: as
conversões de valor do binding Lua, o snapshot de input 2D, o relógio do loop principal e o
caminho de afinação do jogo de balanço. Começou por um teste que estava **a falhar nesta
árvore**, e foi ele que levou ao primeiro item.

### 1. Todos os jogos começavam por simular um quarto de segundo que não existiu

`run_current` não reiniciava o `FrameClock`, cujo `last` é fixado em `Engine::new`. O
primeiro `tick()` de um run reportava tudo o que aconteceu entre a construção e o loop —
criação de janela, renderer e mixer, mais todos os assets que o chamador carregou antes de
arrancar — e isso era integrado como se fosse um frame. Medido: um run de 3 frames depois de
100 ms de preparação reportou **13** passos fixos e 0,131 s de jogo. Num console é a bola já
a rolar, o jogador já caído, e um primeiro `fps()` que é ficção.

O caminho de mudança de cena **já** reiniciava o relógio exactamente por esta razão; o
início do run é o mesmo acontecimento e tinha sido esquecido. Correcção de uma linha em
`run_current`, com teste que dorme 200 ms antes do loop e afirma **0 passos** no primeiro
frame — contra o código antigo dá 12.

**Como apareceu:** o `lua_smoke` falhava com «quit() ... got 2» tanto nesta árvore como em
`HEAD`. Investigar a causa revelou o relógio; a asserção do teste, porém, era ela própria
frágil (ver o item 6).

### 2. Um script Lua derrubava o processo com uma côr

`parse_hex_color` comparava `digits.len()` — **bytes** — e depois fatiava com intervalos de
bytes. `"日日"` tem 6 bytes e 2 caracteres, portanto passava o ramo `6 | 8` e o corte em
`0..2` partia um caractere ao meio: `byte index 2 is not a char boundary`, um panic Rust
levantado de dentro de um callback. O próprio `lib.rs` do binding diz que um script recebe
erros e não crashes. A string passou a ser validada como hexadecimal ASCII antes de ser
fatia­da, que é o que uma côr hexadecimal é por definição.

### 3. Um quit numa thread parava o engine de outra

`QUIT_REQUESTED` era um `AtomicBool` **global** enquanto o engine é thread-local (ADR-012):
duas threads com um engine cada partilhavam a flag, portanto `giochi_engine_request_quit`
na thread A terminava o loop da thread B, e dentro de um callback
`giochi_engine_is_running` respondia a partir do estado da outra thread. É o **mesmo**
defeito que o `RUN_IN_PROGRESS` tinha, encontrado da mesma maneira — e o comentário ao lado
do `RUN_IN_PROGRESS` apontava para ele desde a correcção anterior.

### 4. Teclas e botões ficavam presos ao perder o foco

O SDL não entrega `KeyUp` para uma tecla que estava premida quando o foco é tirado, e o
`apply_event` da segunda auditoria já tinha passado pelo `catch-all` sem notar que
`WindowEvent::FocusLost` caía lá dentro. Quem fazia alt-tab a meio de um passo continuava a
andar até o processo terminar, e um botão do rato premido continuava a ler-se como arrasto.
O `FocusLost` passou a limpar o estado retido dos dois snapshots e **deliberadamente** não
sintetiza arestas de release: um jogo ligado a «soltar para saltar» dispararia no alt-tab, e
o engine não distingue os dois casos.

### 5. `BalanceConfig::sanitised` guardava um campo em oito, e o próprio doc estava errado

Dizia que `fixed_step` «é o que importa»; um teste desmentiu-o.

| Campo | Valor «razoável» | O que acontecia |
|---|---|---|
| `fall_duration` | `0.0` («renascer já») | nunca satisfaz `fall_timer > 0.0` ⇒ nunca renasce; a bola fica fora do tabuleiro e `falls` sobe **por frame** (77 e a contar após 1 s) |
| `ball_radius` | `0.0` | ângulo de rolamento ÷ 0 ⇒ quaternion de spin `NaN` ⇒ bola invisível |
| `platform_size` | `0.0` / `-4.0` | `edge_proximity` = `0/0`; tamanho negativo ⇒ bola «caída» no centro, a ronda nunca começa |
| `damping` | `NaN` | `powf` propaga ⇒ velocidade e posição `NaN`, que já não compara como caída |

Todos os campos passam a ser trazidos para um intervalo executável, com aviso por
substituição, e `Ball::has_fallen`/`edge_proximity` deixaram de confiar num config que não
veio de `sanitised`.

### 6. A luz deixava passar um `ambient` `NaN`

`DirectionalLight::sanitised` usava `ambient.clamp(0.0, 1.0)`, e `f32::clamp` devolve `self`
para `NaN` — ao contrário de `f32::max`, que é por isso que `specular` e `shininess` já
estavam seguros. O `NaN` chegava a `u_ambient_strength`, o `gl_FragColor` ficava `NaN` em
todos os fragmentos e o frame ficava preto: exactamente a falha que a função documenta
prevenir. É alcançável a partir de C, onde `GiochiDirectionalLight` não tem construtor e um
campo esquecido é o que estava na pilha. Os três escalares passam a ser finitos, com tecto
finito no `specular` e no expoente.

### 7. Um teste afirmava uma propriedade temporal que o código não tem

O `lua_smoke` exigia que `quit()` parasse o run em **pelo menos 3 frames de display**, mas
`update` corre por passo fixo e um frame absorve todos os passos que o seu tempo cobre —
incluindo o trabalho do primeiro frame. Nesta máquina o primeiro `present` custou ~120 ms e
o run fechou em 2 frames. Passou a afirmar o que o contrato diz: a condição de quit disparou
(`update` correu ≥ 3 vezes) e o run parou muito antes do limite de 500 frames.

### Método

Cada correcção foi provada ao contrário: o teste novo foi executado **contra o código
antigo** e confirmado a falhar, antes de ficar. Os seis casos têm teste de regressão — um
deles no consumidor C (`c_smoke_3d.c` passa uma luz com `NAN`/`INFINITY` em todos os
campos), porque é aí que o defeito é alcançável.

## Terceira auditoria — a luz estava no contrato e não no header
Data: 2026-11-08

Terceira passagem, agora a comparar **três** descrições da mesma fronteira entre si: o
contrato (`docs/C_ABI_CONTRACT.md`), o header gerado (`giochi.h`) e os símbolos exportados
pelo `libgiochi.so`. Uma delas tinha de estar errada, e duas estavam.

### 1. `GiochiDirectionalLight` não existia no header

A §9.4a do contrato define a struct desde a fase 13, com tamanho e alinhamento escritos, e
o `giochi.h` afirma ser essa mesma especificação. Mas o `cbindgen.toml` listava apenas
`giochi-engine` em `include` — a crate `giochi-engine-3d` não estava lá, portanto o tipo
nunca era emitido. Um consumidor C que lesse o contrato encontrava uma struct que o
compilador dizia não existir.

### 2. `giochi_renderer3d_set_light` estava documentada e não implementada

A §9.4a descrevia o comportamento da função e a §10.6 remetia para ela; a função não estava
em lado nenhum do crate. O efeito prático: `GIOCHI_SHADER_PHONG` era anunciado como um dos
três shaders que o engine traz, e o seu único input era inalcançável a partir de C. O
consumidor ficava com o sol por omissão e sem forma de o mover.

Isto é o inverso do `draw_mesh`, que tinha o problema oposto na fase 14 (a assinatura não
tinha o parâmetro que a função precisava, e o contrato foi corrigido). Aqui o contrato já
estava certo; faltava o código que lhe correspondia.

Correcção: a função passa a existir, com `validate_engine` igual à das outras (NULL →
`INVALID_ARGUMENT`, ponteiro que não é o engine vivo → `INVALID_HANDLE`) e a mesma
sanitização do `RenderContext3D::set_light`, para que um chamador não consiga produzir um
frame preto por deixar `shininess` a zero (`pow(x, 0)` é 1 em todo o lado) ou uma direcção
de comprimento nulo (que normaliza para NaN).

### Como foi verificado

- `c_smoke_3d.c` passou a **afirmar os tamanhos do contrato em tempo de compilação**:
  `_Static_assert(sizeof(GiochiDirectionalLight) == 88)`, e 28/32 para `GiochiVec3` e
  `GiochiColor3D`. Assim é o compilador C — o lado que realmente faz o layout — que detecta
  um desvio, e não um teste Rust que concorda com o layout Rust.
- O mesmo teste exercita a função: luz válida aceite, `NULL` recusado com mensagem,
  engine destruído devolve `INVALID_HANDLE` em vez de *use-after-free*, e uma luz toda a
  zeros não impede o frame seguinte de desenhar.
- `python_smoke_3d.py` passa uma luz pela fronteira a partir de uma **segunda**
  implementação de FFI, que é onde um erro de layout por ponteiro apareceria.
- Contra o header antigo o teste **não compila** — é essa a prova de regressão, verificada
  antes de a correcção ficar.

### O que ficou por verificar, e porquê

O `libgiochi.so` ARM64 compilado exporta **74** símbolos `giochi_*`, entre eles
`giochi_renderer3d_set_light`, e os dois consumidores C (`c_smoke.c`, `c_smoke_3d.c`)
compilam e ligam para aarch64 contra ele. **A execução no console não aconteceu:** a meio
do deploy o aparelho desapareceu da rede — o adaptador USB-Ethernet `enx0247494f4348`
deixou de existir no host, portanto foi o cabo ou a alimentação, não o SSH. O script foi
interrompido.

Consequência a ter em conta quando o aparelho voltar: o `hardware-check.sh` liberta o
console fazendo `chmod 0644` no launcher, e essa alteração **persiste** se a energia cair
antes do `restore_console`. Se o ecrã ficar preto no próximo arranque:

```sh
ssh root@10.55.0.2 'chmod 0755 /opt/giochi/apps/launcher/bin/giochi-launcher;
                    rm -f /run/giochi/launcher-parado;
                    for p in $(ps | grep "[g]iochi-init" | awk "{print \$1}"); do
                        kill -TERM "$p"; done'
```

O resto da validação — os quatro consumidores em x86_64 (debug e release), os gates
completos, o `check-aarch64.sh` e os dois jobs de CI — passou.

### O que a terceira passagem confirmou estar correcto

Os tamanhos `28/32/88` batem entre Rust, contrato e C; o alinhamento é 4 em todos; o
`_reserved` continua obrigatório e ignorado; e as quatro funções que tomaram
`validate_engine` na segunda passagem usam-no pela mesma ordem (engine primeiro, argumento
depois), que é a ordem que o `draw_mesh` já tinha.

## Uma falha de CI que era bug real, não flake
Data: 2026-11-08

`unknown_handles_are_reported_not_crashing` começou a falhar no CI e a passar localmente —
a assinatura de um flake, e não era.

`RUN_IN_PROGRESS`, a flag que recusa um `giochi_engine_run` reentrante, era um `AtomicBool`
**global** enquanto o engine é thread-local (ADR-012). Duas consequências:

1. Um run na thread A fazia o `giochi_engine_run_scene` da thread B falhar com "already
   running **on this thread**" — falso, e sem nada que o chamador pudesse corrigir.
2. Os próprios testes do capi corriam em corrida: um teste a entrar num run virava a flag
   enquanto um teste paralelo verificava um código de erro não relacionado. O CI apanhou
   `-7` (SCENE) onde esperava `-1` (INVALID_HANDLE).

A flag passou a thread-local, e o par set/reset passou a ser um guarda com `Drop`: um panic
dentro do loop desenrolava por cima do reset e deixava a thread permanentemente "a correr",
depois do qual **todos** os runs e steps seguintes eram recusados como reentrantes, sem
recuperação possível.

Dois testes de regressão cobrem os dois casos — um run noutra thread, e um panic dentro de
um — e **ambos foram verificados a falhar contra o código antigo** antes de a correcção
ficar.

## Segunda auditoria — 4 defeitos adicionais
Data: 2026-11-08

Segunda passagem, focada nas áreas que a primeira não cobriu: fronteira C, ciclo de vida de
recursos 2D, binding Lua e parsing de argumentos.

### 1. 2D e 3D não podiam coexistir, e diziam-no na língua errada

Ambos os caminhos de criação pedem inicialização de vídeo ao SDL, e o SDL permite **um
`EventPump` por processo**. O segundo a arrancar falhava com
`an `EventPump` instance is already alive` — um tipo interno que o chamador nunca usou, e
sem dizer a regra que se aplica (ADR-037: escolhe-se um renderer, não se misturam). Agora
cada lado recusa com uma mensagem que nomeia a regra e a chamada que resolve, verificado a
partir de C nas **duas** direcções.

**Como apareceu:** foi o meu próprio teste unitário de GL a falhar ao criar um segundo
`Platform`, e o texto do erro era sobre um `EventPump`. Sem isso, um consumidor C veria
isto e não teria por onde começar.

### 2. A C ABI 3D desreferenciava qualquer ponteiro não nulo

`giochi_engine3d_begin_frame`, `_end_frame`, `giochi_renderer3d_clear` e `_draw_mesh`
testavam apenas NULL — sob um comentário `SAFETY` que afirmava que o ponteiro era
"asserted to be the thread's current engine by the same rule the other functions use".
**Essa verificação não existia.** Como `create` recusa um segundo engine por thread, há
exactamente um ponteiro válido em cada momento, portanto a comparação é possível e barata:
um ponteiro obsoleto ou de outra thread passa a devolver `GIOCHI_ERROR_INVALID_HANDLE` em
vez de ser desreferenciado.

### 3. `release_all` declarava sucesso quando algo tinha ficado por libertar

Respondia "os registos estão vazios?", que é pergunta diferente de "os objectos GL foram
apagados?": quem tivesse um clone do `Rc` fazia o `destroy_*` registar um leak enquanto a
entrada desaparecia de qualquer maneira. Passou a contar as referências primeiro e devolve
`false` quando alguma vai ficar por libertar — o comportamento que a **sua própria
documentação já prometia**.

### 4. Um erro de escrita num argumento significava "sem limite de frames"

Flags desconhecidas eram ignoradas e um número inválido virava `None`, portanto
`--frames=3oo` produzia uma execução automática que nunca termina: num CI isso é um
timeout, não uma mensagem. `--frames`, `--trace`, `--obj` e `--quadro` passam a rejeitar
valor ausente ou malformado, flags desconhecidas são erro, e a mensagem lista os flags
realmente aceites em vez de sugerir um `--help` que não existe.

### O que a segunda passagem confirmou estar correcto

`Quat::normalized` devolve a identidade para um quat nulo; `Transform3D::matrix` normaliza
antes de compor; o `Drop` do `AudioSystem` chama `clear`, que pára música e sons antes de
libertar; o parsing de argumentos não indexa vectores; e os scripts não repetem o bug de
parsing que a bateria tinha.

## Auditoria profunda do repositório — 4 defeitos reais
Data: 2026-11-08

Auditoria pedida pelo utilizador. Método: lints agressivos (`clippy::pedantic` e
`nursery`), varrimento de `unsafe`/`unwrap`/`panic`/`TODO` fora de módulos de teste, e
leitura dos caminhos críticos (registos de handles, mixer, loop de jogo, física, ABI).

O que **não** havia, e vale registar: zero `unsafe` fora das chamadas GL obrigatórias,
zero `unwrap`/`expect`/`panic!` em código de produção em todas as crates, zero
`TODO`/`FIXME`, e uma única supressão de lint em todo o código (um `module_inception`
cosmético).

### 1. Todos os meshes e shaders 3D perdiam os objectos GL (o mais grave)

`destroy_mesh` e `destroy_shader` liam o recurso com `HandleRegistry::get`, que
**clona** o `Rc` — contagem 2 — e depois pediam `Rc::try_unwrap`, que exige contagem 1.
Nunca podia ter sucesso. A entrada do registo desaparecia, mas o VAO, VBO, EBO e o
programa ficavam vivos no driver. O único rasto era um `log::warn!` que nenhum exemplo
mostra, porque nenhum inicializa logger.

Pior: os exemplos imprimiam `released: 0 meshes and 0 shaders left`, que conta **entradas
do registo**, não objectos GL. Lia-se como confirmação de uma limpeza que não acontecia.
O `release_all` tinha o mesmo bug, por ser construído sobre as mesmas duas chamadas.

Correcção: `HandleRegistry::take` remove e devolve a única referência. O `remove` foi
**eliminado** — é a forma que convida ao erro. Teste:
`destroying_a_resource_really_deletes_its_gl_objects` pergunta ao driver com
`glIsBuffer`/`glIsProgram` antes e depois, e foi verificado a falhar contra o código antigo.

### 2. `destroy_sound` libertava um `Mix_Chunk` que podia estar a tocar

O SDL_mixer guarda o ponteiro do chunk enquanto um canal o reproduz; libertá-lo a meio é
use-after-free na thread do mixer — áudio corrompido e depois crash. O `destroy_music`
sempre fez `halt()` antes; o caminho dos sons foi esquecido. Corrigido, e o doc explica
porque tem de ser todos os canais: a crate `sdl2` não permite perguntar *qual* chunk um
canal tem (`Chunk::PartialEq` inclui a flag de posse e o ponteiro cru é privado).

### 3. `fixed_step` a zero (ou negativo) pendurava o jogo para sempre

Os campos de `BalanceConfig` são públicos e `BalanceGame::update` faz
`while accumulator >= fixed_step` subtraindo o passo: zero nunca progride, negativo sobe o
acumulador. O jogo congelava sem erro e sem frame. `BalanceConfig::sanitised` limita a
1 ms e `BalanceGame::new` aplica-o. O teste afirma o valor **antes** do `update`, para uma
regressão falhar em milissegundos em vez de consumir o timeout do CI.

### 4. `draw_line` ignorava o guarda de coordenadas

Convertia com `as i32` enquanto todos os outros caminhos do módulo passam por
`to_sdl_coord`, que mapeia não-finitos para 0 e limita o resto. O `as` do Rust satura,
portanto um extremo infinito virava `i32::MAX`/`i32::MIN` e era entregue ao clipping
inteiro do SDL. (Para `NaN` os dois caminhos dão 0, e o comentário da correcção di-lo em
vez de exagerar o caso.)

### 5. Documentação que não correspondia ao código

`destroy_music` afirmava parar a reprodução apenas quando o handle era a faixa a tocar.
Para sempre, porque não há API para saber qual toca. O código estava certo e a frase não.

### Um falso-verde apanhado durante a própria auditoria

A primeira versão dos testes de GL criava dois `Platform` no mesmo processo; o segundo
falha, o teste imprimia "skipped" e o resultado aparecia como **`ok`**. Um teste saltado
reportado como verde é precisamente a classe de problema que esta auditoria procurava, e
foi corrigido fundindo tudo num único teste com um só contexto.

## Segunda validação em hardware **diferente**: Powkiddy x55 (Mali-G52)
Data: 2026-11-07

O aparelho ligado em `10.55.0.2` passou a ser um **Powkiddy x55** — não o PX30/R35S.
Confirmado por `hostname` (`giochi-system-x55`) e pelo kernel: `panfrost ... mali-g52 id
0x7402`, num RK3566. **Toda a bateria de testes passou**, sem alterar uma linha de código:

| Check | PX30 / Mali-G31 | **x55 / Mali-G52** |
|---|---|---|
| `demo --verify` | OK | **OK** |
| `demo --quadro` | 640×480 | **720×1280** (painel retrato) |
| `lua mini_game` | 59,8 fps, 0 texturas vivas | **59,9 fps, 0 texturas vivas** |
| `c_smoke` (parte I) | `abi 2, engine 0.2.0` | **`abi 2, engine 0.2.0`** |
| **`c_smoke_3d` (parte II)** | **ok** | **ok** |
| `cube_demo` | GLES 2, VAO sim, 0 erros | **GLES 2, VAO sim, 0 erros** |
| `mini_fps` | Phong, 24 caixotes | **Phong, 24 caixotes** |
| `ball_balance` | p50 1,07 / p99 3,77 ms | **p50 1,10 / p99 3,95 ms** |

Isto vale mais do que repetir o teste no mesmo aparelho: **dois SoCs, duas GPUs e duas
geometrias de painel** diferentes (640×480 paisagem, 720×1280 retrato), com o mesmo binário
compilado uma vez. É a evidência de que a camada 3D e o ABI não estão afinados para um
aparelho. Em particular, o `aspect` derivado do drawable (ADR-035) e o `BalanceView`
testado a 4:3 e 16:9 sobrevivem a um painel de 9:16 sem ajuste.

### Bug corrigido no `hardware-check.sh` (encontrado por esta troca)

O registo da bateria era escrito separado por espaços e lido com `read -r a b c d`. Neste
aparelho o `status` é **"Not charging"** — com espaço — portanto todos os campos depois
dele deslizaram: a tensão passou a ser a string `"charging"` e o mínimo ficou com o valor
da tensão. Passou despercebido porque a condição de recusa não disparou por acidente
(`charging=yes`). O registo passou a usar `|` como separador e o código passou a avisar
quando a capacidade não é numérica, em vez de falhar sob `set -e`.

## Validação da C ABI v2 no PX30 (Mali-G31) — completa
Data: 2026-11-07

A parte II do ABI estava validada em x86_64 (Mesa/EGL) mas não no console. Com o
aparelho de volta (18 % de bateria, 4,048 V — desta vez acima do mínimo de projecto),
correu o `scripts/hardware-check.sh` completo, que agora compila, instala e executa o
consumidor C da parte II.

Todos os checks passaram:

| Check | Resultado no Mali-G31 |
|---|---|
| `demo --verify` | `bootstrap OK` |
| `demo --frames 120 --quadro` | 640×480, 60,0 fps |
| `lua mini_game` | 59,8 fps, pontuação 1, 3 vidas, **0 texturas vivas** |
| **`c_smoke` (parte I)** | **`OK (abi 2, engine 0.2.0)`** |
| **`c_smoke_3d` (parte II)** | **`ok`** |
| `cube_demo` | GLES 2, VAO sim, 0 erros GL |
| `mini_fps` | Phong, **24 caixotes baixos**, 0 erros GL |
| `ball_balance` | p50 1,11 ms, p99 4,74 ms, 0/120 acima de 20 ms |

O `c_smoke_3d` é a prova que faltava: um programa **escrito em C**, compilado com
`-Wall -Wextra -Werror` contra o `giochi.h` gerado, ligado ao `libgiochi.so` do
aarch64, a criar um engine 3D, desenhar três frames de um cubo iluminado, exercitar
todos os caminhos de erro e desmontar tudo — no hardware. A parte II do ABI funciona
numa linguagem que não é Rust, no dispositivo.

## Release `v0.2.0` — re-apontada para levar a documentação da 2.ª validação
Data: 2026-11-07

A tag foi primeiro criada em `f8f1aeb`, antes de existir o registo da validação no
Powkiddy x55. Isso deixava o arquivo publicado com um `PROGRESS.md` que **não mencionava**
essa validação — enquanto o corpo da release dizia, textualmente, "See ... PROGRESS.md for
what was validated where". A release apontava para um documento que, dentro do próprio
arquivo, não dizia o que ela afirmava.

Corrigido re-apontando a tag para `cb1eb19`. Entre os dois commits só mudam `PROGRESS.md`
e `scripts/hardware-check.sh`, e o segundo nem sequer viaja no arquivo — portanto **os
binários são equivalentes**; o que muda é a documentação embarcada. Verificado depois do
rebuild: o `PROGRESS.md` do arquivo publicado menciona o x55 e o Mali-G52, o demo arranca,
e os dois consumidores C compilados contra o `include/` do arquivo ligam ao `lib/` do
arquivo e passam (`OK (abi 2, engine 0.2.0)` e `ok`).

## Release `v0.2.0` — publicada e verificada a partir do artefacto publicado
Data: 2026-11-07

Publicada (não draft) com os dois arquivos. A verificação foi feita **sobre o que está
publicado**, descarregado do GitHub — não sobre a build local:

| Verificação no arquivo x86_64 publicado | Resultado |
|---|---|
| `giochi-demo --verify` | `bootstrap OK` |
| `giochi-demo lua lua/mini_game.lua` | pontuação, 3 vidas, **0 texturas vivas** |
| `c_smoke` compilado contra o `include/` do arquivo e ligado ao `lib/` do arquivo | **`OK (abi 2, engine 0.2.0)`** |
| `c_smoke_3d` (parte II) contra o mesmo | **`ok`** |

No arquivo ARM64 publicado: todos os binários — `giochi-demo`, `lib/libgiochi.so`,
`bin/cube_demo`, `bin/mini_fps`, `bin/ball_balance` — são ELF **ARM aarch64**; o
`giochi.h` diz `GIOCHI_ABI_VERSION 2` e `0.2.0`; e o `libgiochi.so` exporta as **16**
funções da parte II.

**O arquivo ARM64 não pôde ser executado no console.** A bateria colapsou de 18 % para
**0 %, 0,019 V** durante a sessão. O carregador passou a `online=1` e a carregar a
**2,2 mA** — um trickle de pré-carga, que num pack de 4 Ah levaria semanas. Correr GLES
nessas condições é o cenário exacto que já apagou o rootfs deste aparelho duas vezes,
portanto não foi feito. O que sustenta a release ARM64 é a validação feita **20 minutos
antes**, com a mesma fonte (ver a secção acima) mais a verificação estrutural do arquivo.

### Três bugs do workflow de release, encontrados porque a verificação finalmente correu

O passo `verify-release-artifact.sh` tinha sido escrito depois de a `v0.1.1` já estar
publicada, e nunca tinha executado. Quando executou:

1. **O job `release` não fazia checkout** — não tinha o script.
2. **`cargo build --workspace --examples` filtra os targets** em vez de os acrescentar:
   compilava os exemplos e **saltava** o `giochi-demo` e o cdylib `libgiochi`, deixando
   uma biblioteca de 0.1.1 sob um header de 0.2.0. Apanhado pela comparação do header do
   arquivo com a biblioteca do arquivo.
3. **O job de publicação não tinha SDL2** — `undefined reference to SDL_*`.

E dois na própria publicação:

4. **`generate_release_notes: true` com `body_path` duplicava a página** a cada re-execução.
5. **`action-gh-release` não reescreve o body de uma release existente.** A tentativa de
   correcção anterior removeu a causa mas não o que já estava escrito, e **reportou
   sucesso** com a página ainda errada. Resolvido com um passo `gh release edit
   --notes-file` depois, que torna a re-execução idempotente.

## Release `v0.2.0` — verificada e publicada
Data: 2026-11-07

A tag `v0.2.0` foi criada, o workflow `Release` correu verde e a release está
publicada **como draft**, à espera de revisão humana — que é o que o próprio
workflow faz de propósito.

Publicar não foi imediato: a verificação do arquivo apanhou **dois bugs reais** no
workflow, que nunca tinham executado porque o passo de verificação foi escrito depois
de a `v0.1.1` já estar publicada.

1. **O job `release` não fazia checkout.** Ficava sem `scripts/verify-release-artifact.sh` e
   falhava com "No such file or directory".
2. **`cargo build --workspace --examples` filtra os targets em vez de os acrescentar.**
   Compilava os exemplos e as dependências deles, e **saltava** o `giochi-demo` e o
   cdylib `libgiochi`. Os dois ficaram artefactos de 0.1.1 enquanto o `giochi.h` dizia
   0.2.0. Foi a verificação do arquivo — que compara o header do arquivo com a biblioteca
   do arquivo — que o apanhou, com `giochi_abi_version() == GIOCHI_ABI_VERSION` a dar
   1 contra 2.
3. **O job de publicação não tinha SDL2.** O `libgiochi.so` tem `NEEDED` para SDL2,
   SDL2_image e SDL2_mixer, portanto compilar e correr o consumidor C sem elas dá uma
   parede de "undefined reference to SDL_*".

Depois das três correcções, a verificação local do arquivo passa de ponta a ponta:
header 0.2.0, **73 símbolos `giochi_*` exportados**, `c_smoke (OK (abi 2, engine
0.2.0))`, e o demo e o jogo Lua continuam a funcionar com os PNG apagados.

Os três exemplos 3D passam a viajar em `bin/` nos dois arquivos, e o job ARM64 verifica
que são realmente AArch64 — 3D como biblioteca partilhada que ninguém consegue correr é
meia entrega.

## Entregue na fase 14 — C ABI 3D, parte II (`GIOCHI_ABI_VERSION 2`)
Data: 2026-11-07

Pedido: expor o 3D via C ABI, regenerar `giochi.h` com a versão 2, e prová-lo com
consumidores que não são Rust.

### O que existe

- `giochi-engine-capi/src/lib3d.rs` — 17 funções e o tipo opaco `GiochiEngine3D`.
- `giochi.h` (1331 linhas) com `#define GIOCHI_ABI_VERSION 2`, a declaração opaca
  `typedef struct GiochiEngine3D GiochiEngine3D;`, e os tipos de valor 3D
  (`GiochiVec3` 28 B, `GiochiQuat` 32 B, `GiochiColor3D` 32 B, `GiochiTransform3D`
  104 B, `GiochiCamera3D` 116 B, `GiochiWindowConfig` 44 B).
- `GIOCHI_SHADER_FLAT` / `_TEXTURED` / `_PHONG`.
- Quatro consumidores reais, todos verdes: `c_smoke.c` e `python_smoke.py` (parte I,
  provando que não regrediram), `c_smoke_3d.c` e `python_smoke_3d.py` (parte II).
- `tests/rust_ffi_3d.rs` — 8 testes, incluindo o layout dos tipos e o ciclo completo.
- `docs/C_ABI.md` §9 (tutorial 3D completo), ADR-041, contrato §10 revisto.

### Três decisões tomadas ao implementar

1. **O engine implícito.** `giochi_mesh_*` e `giochi_shader_*` não levam engine no
   contrato, mas um mesh é um objecto GL e destruí-lo exige o contexto que o criou. A
   regra passou a ser "o engine criado mais recentemente nesta thread", e **criar um
   segundo engine na mesma thread é recusado**. Sem essa recusa, "mais recente" seria
   uma regra que o chamador podia quebrar por acidente: criar A, criar B, destruir um
   mesh de A, e o destroy olhava para o registry de B e dizia `INVALID_HANDLE` para um
   handle perfeitamente válido. Com um engine por thread o mapeamento é bijecção.
   (ADR-041)
2. **`draw_mesh` ganhou um `GiochiColor3D`.** O contrato não o tinha. Um mesh na parte II
   é geometria sem material, portanto sem cor todos os draws usavam a cor de fundo e
   ficavam invisíveis. A parte II ainda não tinha saído — é exactamente a altura em que
   um contrato se corrige em vez de se contornar com estado escondido. (contrato §10.7)
3. **A versão passou a ser `>=`, não `==`.** O `c_smoke.c` da parte I afirmava
   `giochi_abi_version() == 1` e ficou vermelho assim que a versão subiu para 2 — o que é
   o comportamento correcto de um teste a apanhar uma regra errada. Um consumidor da
   parte I tem de testar "pelo menos a versão com que fui compilado"; é isso que está
   agora escrito, no teste e no `giochi.h`.

### Adições ao contrato além da tabela §10

- `giochi_transform3d_identity` e `giochi_transform3d_from_translation`: um
  `GiochiTransform3D` zerado tem **escala zero** e não desenha nada — uma armadilha que em
  Rust não existe (`Default` é o identidade) mas que em C se escreve sem dar por isso.
- `giochi_mesh_create_cube` e `giochi_shader_builtin`: sem elas, o menor programa C 3D
  precisava de um OBJ e de três ficheiros GLSL em disco. O §11 já dizia "ficheiros ou
  built-ins", portanto a segunda metade estava por cumprir.

### Nota de verificação

Validado em x86_64 (Mesa/EGL, `offscreen`) com os quatro consumidores. **Não validado no
PX30** porque o aparelho estava inacessível durante a fase; o
`scripts/hardware-check.sh` passou a compilar, instalar e correr `c_smoke_3d` no console,
portanto a validação acontece no próximo deploy.

## Validação de `ball_balance` no PX30 (Mali-G31) — dois bugs encontrados
Data: 2026-11-07

O jogo foi finalmente executado no aparelho. Correr no hardware encontrou dois bugs que
o desktop não podia mostrar, e ambos invalidavam exactamente aquilo para que o jogo
existe.

### 1. O relógio do trabalho por frame era lido depois do swap

`end_frame` no KMSDRM bloqueia até ao vsync. Medir depois dele cobra a **todos** os
frames os 16,7 ms de espera, portanto:

- o indicador de engasgo ficava permanentemente no limiar (16,7 ms), nem verde nem
  vermelho, sempre a dizer que o jogo ia a falhar;
- os percentis reportados (`frame work: p50 16.67`) descreviam o painel a refrescar e
  não o jogo.

Medido depois da correcção, no Mali-G31: **p50 1,07 ms, p99 3,77 ms** em 240 frames,
0 frames acima de 20 ms. Ou seja, o jogo tem ~13 ms de folga a 60 Hz. O `scripts/
hardware-check.sh` agora falha se o p99 reportado se aproximar de um intervalo de
refrescamento, para isto não voltar.

O `--trace` passou a chamar ao campo `work` em vez de `dt`: é o custo do jogo, não um
intervalo entre frames.

### 2. Os dois indicadores de latência estavam fora do campo de visão

O painel do console é 640×480 — **4:3**, portanto mais estreito do que uma janela
1280×720. Os marcadores tinham sido colocados a olho num ecrã 16:9:

| Marcador | ndc a 16:9 | ndc a 4:3 |
|---|---|---|
| Indicador de engasgo | −0,90 | **−1,21 → fora do ecrã** |
| Marcador de input, centrado | +0,64 | +0,85 |
| Marcador de input, stick a fundo | +0,90 | **+1,21 → fora do ecrã** |

Confirmado na captura: a 640×480, **zero** pixéis azuis e **zero** verdes. O
utilizador veria a plataforma e a bola e nenhum dos dois indicadores que explicam de
onde vem o atraso.

Correcção: a câmara e as âncoras dos marcadores passaram para
`giochi_engine_3d::game::BalanceView`, e `every_marker_stays_on_screen` projecta os dois
marcadores através dessa câmara a **1280×720 e 640×480**, em toda a gama do stick,
exigindo `|ndc| < 0,85`. Depois da correcção, na captura do aparelho: marcador azul
1482 px, indicador verde 1482 px, ambos dentro do quadro.

### Instalado como aplicação do console

O jogo não ficou só num directório: está registado no lançador, portanto aparece no menu
do aparelho e arranca com o comando, sem SSH.

| O quê | Onde |
|---|---|
| Catálogo | `/opt/giochi/apps/index.json` (entrada `equilibrio`; cópia de segurança em `index.json.bak`) |
| Instalação | `/user/apps/equilibrio/` — `bin/ball_balance`, `metadata.json`, `capa.png` |
| Cópia de trabalho | `/opt/giochi/bin/ball_balance` (a que os scripts de teste usam) |

Verificado no aparelho: depois de reiniciar o lançador, ele arrancou o jogo sozinho —
`/proc/<pid>/cmdline` = `/user/apps/equilibrio/bin/ball_balance`, `cwd` =
`/user/apps/equilibrio`, RSS 20 MB, 11 % de um núcleo (bloqueado no vsync a 60 Hz). Ao
terminar, o lançador recuperou o DRM master e voltou ao menu. O ciclo completo funciona.

A `capa.png` (320×320 RGBA, o mesmo formato da do Cobrinha) é um placeholder gerado por
código — a plataforma inclinada e a bola, nas cores do jogo. Vale a pena substituí-la.

### 3. `Mat4::transform_point` não divide por `w`

Encontrado ao escrever o teste acima. Espelha o `transform_point3` do `glam`, que
**afirma** que a linha de baixo é `[0, 0, 0, 1]` — ou seja, é só para matrizes afins.
Passar-lhe uma matriz de projecção devolve coordenadas de *clip*, que se parecem com
números normais. Foi por isso que os marcadores fora do ecrã passaram despercebidos.
`Mat4::project_point` faz a divisão e devolve `None` para um ponto atrás do olho; o
`transform_point` ficou documentado como afim.

## Entregue na fase 13 — Iluminação direcional (Phong)
Data: 2026-11-07

Pedido (opcional no prompt da extensão v2.1, mas implementado): luz direcional com
ambiente, difusa e especular, para a face de cima de um cubo se distinguir de uma
lateral sem recorrer ao wireframe.

### O que existe

- `render3d/light.rs` — `DirectionalLight`, `#[repr(C)]`, 88 bytes, só `f32`/`u32`.
  `sun()` dá um sol branco inclinado; `with_*` para o resto; `sanitised()` é o que o
  renderer guarda.
- `shaders/phong.vert` / `phong.frag` — GLSL ES 1.00, Blinn-Phong. As varyings são
  **world space**: em view space o sol passaria a seguir a câmara.
- `Mat4::normal_matrix()` — `transpose(inverse(mat3(model)))` na CPU, porque GLSL ES
  1.00 não tem `inverse()`.
- `BuiltinShader::Phong` + `reads_lighting()`; `RenderContext3D::set_light` / `light()`.
- `tests/lighting.rs` — 7 testes que leem o framebuffer de volta.
- `mini_fps` passa a desenhar com Phong e um sol explícito, e imprime os parâmetros.
- `docs/3D.md` §5.1 "Lighting", ADR-040, secção 9.4a do `docs/C_ABI_CONTRACT.md`.

### Três decisões que não são óbvias (ADR-040)

1. **Uma luz por frame, no renderer.** Por mesh exigiria registo, handle e tempo de vida
   para algo que todas as cenas deste repositório definem uma vez. O custo por draw é de
   cinco uniforms de qualquer maneira.
2. **`direction` é o sentido em que a luz viaja.** `(0, -1, 0)` ilumina um chão visto de
   cima. O shader nega o vector uma vez. A convenção contrária é igualmente comum, e é
   por isso que está escrita em dois sítios.
3. **Matriz de normais na CPU.** O shader `flat` da fase 11 usava `mat3(u_model)` e estava
   correcto só por acidente: nada até à fase 12 escalava um objecto de forma não uniforme.

### Bug encontrado ao construir isto

**Os primeiros testes passavam pela razão errada.** As bandas de amostragem
(`0.58..0.86` e `0.14..0.42` da altura) ficavam **fora** da silhueta da esfera — o
projectado tem ~52 px de raio numa janela de 120 px, e a câmara a 5 unidades punha o
equador no centro. O teste comparava "superfície iluminada" com "fundo preto" e passava
com a luz apontada para qualquer lado. A correcção foi aproximar a câmara para 2 unidades
(silhueta de ~60 px, o equador continua em `y = HEIGHT/2`) e amostrar um **rectângulo**
estreito sobre o eixo vertical, que se prova dentro da silhueta. O perigo real é que o
teste era verde: um teste de pixel satisfeito pela geometria errada é pior do que nenhum.

### O critério de aceitação não era observável

O prompt pede "`mini_fps` com cubos iluminados (face superior mais clara que lateral)".
Durante a fase 13 isso não era observável, e nada o dizia: o `mini_fps` desenhava
obstáculos de 2 m vistos por um caminhante com os olhos a 1,7 m, portanto a face de cima
de cada cubo ficava sempre **acima** da câmara e só se viam as laterais. Os testes de
iluminação verificavam o comportamento num cubo colocado por eles próprios — é um bom
teste unitário e não é a verificação de aceitação.

Correcção:

- O `mini_fps` passa a desenhar **24 caixotes baixos** (0,6 m, entre os obstáculos), e
  reporta quantos desenhou. É isso que põe uma face de cima no ecrã enquanto se caminha, e
  o CI passa a exigir que sejam mais de zero.
- `a_crates_top_face_reads_brighter_than_its_side_the_phase_13_acceptance_check` mede-o com
  os números do próprio exemplo — tamanho do caixote, altura dos olhos e a luz exacta do
  `mini_fps` — projectando um ponto na face de cima e outro na frontal com
  `Mat4::project_point` e amostrando um pequeno quadrado à volta de cada. Projectar em vez
  de adivinhar onde as faces calharam é o que impede as amostras de caírem no fundo.

### O que a fase 13 não muda

`flat` e `textured` estão byte a byte iguais à fase 11, portanto os caminhos 2D e 3D já
validados não podem regredir por causa de uma luz. `ball_balance` continua em `flat`: os
limiares de cor do CI estão afinados para ele, e a bola é uma esfera vista através de uma
escala uniforme, onde `mat3(u_model)` é exacto.

## Entregue — `ball_balance`, o jogo para medir latência
Data: 2026-11-07

Pedido: um jogo em que se consiga **sentir** a latência e a resposta a comandos —
uma superfície plana suspensa e uma bola que o jogador mantém em cima inclinando a
superfície.

### O que existe

- `giochi-engine-3d/src/game/balance.rs` — a física, **pura e sem GL**. `BalanceGame`
  recebe `(stick_x, stick_z)` e o tempo do quadro; devolve posição e velocidade da
  bola, inclinação da plataforma, queda em curso e pontuação. Por não tocar no
  renderer, os testes correm em CI sem ecrã nenhum.
- `giochi-engine-3d/examples/ball_balance.rs` — o jogo. Plataforma de 6,5 m, bola de
  0,55 m de raio, inclinação máxima de 22°.
- `giochi-engine-3d/src/mesh/primitives.rs::sphere` — a bola, uma esfera UV gerada por
  código; nenhum asset para levar para o console.

### Três indicadores, para separar as fontes de atraso

1. **Marcador de input** (cubo azul) — segue o stick **sem física nenhuma**. Se ele
   atrasa em relação ao polegar, o atraso está no input ou no ecrã, não no jogo.
2. **Plataforma** — inclina a partir do mesmo input, um quadro depois do marcador.
3. **Bola** — soma a simulação aos dois anteriores.

O cubo à esquerda é um indicador de engasgo: verde dentro dos 60 Hz, âmbar a
aproximar-se, vermelho acima. Um stutter vê-se no ecrã sem consola nenhuma.

### Bugs encontrados ao construir isto

1. **Eixo X invertido.** Rodar sobre +Z por um ângulo positivo *levanta* o lado +X,
   portanto rolar para a direita precisa do ângulo **negativo**. A primeira versão
   usava o ângulo positivo e a bola ia para o lado contrário ao stick. O sinal do
   eixo Z já estava certo — a assimetria é o que torna o erro fácil de escrever e
   difícil de ver. Fixado em `tilt_from_input`, com quatro testes a fixar a direção
   (direita, esquerda, perto, e independência dos dois eixos).
2. **Resposta demasiado mole.** Com 12° de inclinação máxima e muito atrito a bola
   andava 0,55 m em 1 s num tabuleiro de 4,5 m de meio-lado: não servia para julgar
   latência, porque nada de mau acontecia. Passou a 22° de inclinação, menos atrito,
   tabuleiro de 6,5 m — a bola fica comprometida em ~2 s de stick a fundo.
3. **`drawable_size` obsoleto.** O exemplo lia o tamanho do `RenderContext3D`, que só
   o aprende dentro de `begin_frame`; na primeira frame recebia o `(1, 1)` inicial e
   o `--quadro` gravava um BMP de 1×1. Passou a perguntar ao `Window`.
4. **Rampa de cor ilegível.** A bola ficava oliva a meio tabuleiro, com uma cor
   próxima do cubo verde do indicador de engasgo. Passou a bola clara que só aquece
   no último terço do caminho até à borda.

### Medido

| Onde | Comando | Resultado |
|---|---|---|
| Mesa 26.0.8 / RX 580, offscreen | `--frames 600 --auto` | 600 frames, sem erro GL, trabalho por quadro p50 0,04 ms / p99 0,09 ms / pior 0,17 ms |
| Física | `--frames 200 --auto` | stick +x → `tilt +0.371`, `v_x +0.04 → +0.30`; bola termina em `(+1.29, +1.75)`, direção correta nos dois eixos |
| Unidade | `cargo test -p giochi-engine-3d --lib game::` | 13 testes, 0 falhas |

`--trace N` imprime uma linha por quadro com input, inclinação, posição e velocidade
da bola. Um input que muda no quadro N e uma bola que reage no quadro N é o correto;
no quadro N+3 é um bug que vale a pena encontrar.

## Entregue na fase 12 — Câmera com controlo + `mini_fps`

O walker em primeira pessoa, e o exemplo jogável que a fase pede.

- `math3d/controller.rs`: `CameraController` com yaw/pitch acumulados (não quaternário
  integrado — evita deriva ao fim de uma sessão), pitch travado aquém dos polos, velocidade
  suavizada e passeio normalizado (W+D não é 41% mais rápido que W).
- `AxisInput`: eixos desacoplados da fonte. Teclado é uma fonte; um caminho
  scriptado é outra. Isto permite testar a matemática de movimento directamente e foi
  o que expôs o bug abaixo.
- `examples/mini_fps.rs`: chão texturizado, 24 cubos com inclinações diferentes, WASD,
  Q/E, sprint com shift, rato relativo com ESC a libertar, TAB para wireframe, FPS no log
  uma vez por segundo, `--frames`/`--auto`/`--quadro`.
- `RenderContext3D::set_wireframe`, `Platform::sdl_mouse`.
- Chaves `KEY_E`, `KEY_Q`, `KEY_LEFT_SHIFT` adicionadas à crate 2D (aditivo).

### Bug encontrado pelo próprio exemplo

O modo `--auto` não movia o jogador. A primeira versão chamava
`AxisInput::from_keyboard`, e `KeyboardState` só é populado por eventos SDL reais — num
percurso scriptado não há teclado, logo os eixos ficavam a zero. O sintoma era traiçoeiro:
o FPS imprimia 60,0 e o programa saía com sucesso, mas a posição não mudava. Resolvido com
`update_with_axes` e um teste que assere a **direção** de cada eixo (W → −Z, D → +X,
E → +Y) e que a diagonal não é mais rápida que a linha reta.

### Medido no PX30 (Mali-G31/Panfrost), 2026-11-07 13:40

| Verificação | Resultado |
|---|---|
| `mini_fps --frames 300 --auto` | **60,0 fps** em todos os relatórios, 0 erros GL |
| `mini_fps --frames 1200 --auto` (sem cap) | **57,1 fps** (21 s) |
| Movimento | (0,1.7,8) → (38.2,1.7,−101.0) em 1200 frames |
| Captura no aparelho | BMP 640×480; céu em cima, chão em baixo, cubos com profundidade |
| Libertação | `released: 0 meshes and 0 shaders left` |
| FPS no desktop (`offscreen`) | 60,0 com cap, mesma cena |

**Validado em hardware real.** `--auto` existe precisamente porque "jogável" não é
testável automaticamente: o caminho manual (rato relativo, WASD, TAB, ESC) usa o mesmo
código de movimento, mas o que se pode medir — direção, colisão de profundidade, fps — é
medido.

## Entregue na fase 11 — Pipeline de mesh + shaders

Primeira geometria 3D real na tela: VBO/EBO, shaders GLSL ES 1.00, depth buffer.

- `mesh/vertex.rs`: `Vertex` `#[repr(C)]` + `Pod`, 32 bytes, interleaved
  `position/normal/uv`, upload sem passe de conversão.
- `mesh/gpu_mesh.rs`: `Mesh` com VBO, EBO e **VAO opcional**. `glGenVertexArrays` é
  core só no GLES 3.0; no 2.0 depende de `GL_OES_vertex_array_object`. Sem a extensão,
  os atributos são reespecificados a cada draw — o chamador não vê diferença.
- `shader/program.rs`: compilação com log completo do driver (`glGetShaderInfoLog` /
  `glGetProgramInfoLog`) mais o source; uniformes com cache por nome via `RefCell`.
- `shader/builtin.rs` + `shaders/*.vert|frag`: `flat` e `textured`, `include_str!`ed.
- `mesh/obj_loader.rs`: OBJ via `tobj`, interleaving, normais derivadas quando o ficheiro
  não as traz, múltiplos objectos concatenados com índices rebaseados.
- `mesh/primitives.rs`: `cube` e `plane` procedurais — o exemplo não depende de asset
  binário.
- `render3d/renderer.rs`: `create_mesh`/`destroy_mesh`, `create_builtin_shader`/
  `load_shader`/`destroy_shader`, `draw_mesh`, `release_all`, contadores.
- `examples/cube_demo.rs`: cubo a girar em dois eixos, `--frames`, `--quadro`.

### Detalhe que faz o desenho funcionar

Os slots de atributo são fixados com `glBindAttribLocation` **antes** do link
(`a_position`=0, `a_normal`=1, `a_uv`=2). Sem isso o GLES 2.0 — que não tem
`layout(location=)`) — atribui índices diferentes por programa, e um VAO por mesh não
poderia servir mais de um shader.

### Bugs encontrados pelos testes

1. **Duas faces do cubo com winding invertido** (+X e −X). O teste que verifica só a
   primeira face passava; o que verifica as seis encontrou as duas. Com culling activo o
   cubo parecia oco.
2. **Underflow no loader OBJ**: a passagem de normais percorria a lista de índices
   inteira, então o segundo objecto subtraía um `base` maior que os próprios índices e
   entrava em pânico em debug / corrompia em release.
3. **Teste de sintaxe GLES 3 com falso positivo**: procurava `"out "` e encontrava a
   palavra inglesa "without" num comentário. Agora remove comentários primeiro.

### Medido (GL real, Mesa 26.0.8 / AMD RX 580, `SDL_VIDEODRIVER=offscreen`)

| Verificação | Resultado |
|---|---|
| `cargo test -p giochi-engine-3d` | **138 testes** (106 lib + 9 layout + 3 contexto + 7 matemática + 8 pipeline + 5 doc) |
| Shaders `flat` e `textured` num driver real | compilam |
| Shader inválido | erro com o log do driver e o source |
| Cubo rasterizado | **97 147 pixels** acesos, bbox 313×314 centrada em (643, 357) em 1280×720 |
| Cubo atrás da câmara | **0 pixels** acesos |
| Caminho sem VAO (`GIOCHI_FORCE_NO_VAO=1`) | mesmos pixels que o caminho com VAO |
| `release_all` | 0 meshes, 0 shaders |
| Captura `--quadro` | BMP 1280×720, 3,7 MB, quadrado sólido centrado |
| Build cruzado aarch64 `--all-targets` | linka, `cube_demo` é ELF ARM aarch64 |

**Validado no PX30 (Mali-G31/Panfrost, Mesa 24.0.0), 2026-11-07 12:30.** O teste manual
que a fase exigia foi feito, e a captura de quadro prova que desenhou:

| Verificação | Resultado |
|---|---|
| `cube_demo --frames 300` (GLES 2 padrão) | 300 frames, **0 erros GL**, VAO disponível |
| `GIOCHI_FORCE_NO_VAO=1 --frames 300` | 300 frames, 0 erros GL, caminho de fallback |
| `GIOCHI_GL_VERSION=3 --frames 200` | GLES 3, 200 frames, 0 erros GL |
| `--frames 1200` | **57,1 fps** (21 s) |
| Captura `--quadro` **no aparelho** | BMP 640×480; cubo 209×209 px, 43 162 pixels acesos, centrado em (322,238) com o painel em (320,240) |
| `--obj ../assets/tri.obj` | 3 vértices carregados, 60 frames, 0 erros GL |
| `--obj` inexistente | `asset error: OBJ file does not exist: ...` |
| Memória residente | **19,9 MB** RSS (VmPeak 180 MB) |
| Libertação | `released: 0 meshes and 0 shaders left` |

O cubo centrado no painel 4:3 é a prova de que a fase 10 também está certa no hardware:
o aspect vem do drawable real, não de um 16:9 assumido.

## Entregue na fase 10 — Math 3D

Cinco tipos `#[repr(C)]` com a aritmética em `glam`, que nunca aparece em campo
público.

- `math3d/vec3.rs`, `quat.rs`: `Vec3` (28 bytes) e `Quat` (32 bytes), com
  `normalized()` que devolve zero/identidade em vez de NaN para entradas degeneradas —
  um quatérnio zero vindo do C blankaria o frame sem erro nenhum.
- `math3d/mat4.rs`: `Mat4` coluna-maior, 80 bytes, `as_ptr()` pronto para
  `glUniformMatrix4fv(transpose = GL_FALSE)`. `perspective`, `orthographic`, `look_at`
  devolvem `Err` para frustum degenerado em vez de produzir uma matriz que não desenha.
- `math3d/transform.rs`: `Transform3D` (104 bytes), composição
  **escala → rotação → translação**.
- `math3d/camera.rs`: `Camera3D` (116 bytes), `aspect == 0.0` significa "não resolvido"
  e `projection_matrix()` devolve erro em vez de adivinhar 16:9.
- `RenderContext3D::begin_frame(&window)` agora **define o viewport** a partir do
  drawable real, e expõe `drawable_size()`/`aspect()` para a câmera. Antes o viewport
  nunca era configurado — no KMSDRM, onde o drawable real difere do pedido (ADR-035),
  isso desenharia no canto do painel.
- `tests/math3d_integration.rs`: 7 testes de composição entre tipos.
- `tests/abi_layout_3d.rs` reescrito para usar os tipos reais: 9 testes que travam
  28/32/32/104/116/80 bytes e provam que nenhum tipo SIMD vazou para a superfície.

### Bug encontrado pelos próprios testes

`glam::perspective_rh` mapeia profundidade em **0..1** (Vulkan/D3D); OpenGL ES espera
**-1..1**. A primeira versão usava a errada: toda matriz parecia plausível, nenhum erro
GL, e a geometria só quebraria perto do near plane. O teste que assere o NDC z no near
plane pegou. Corrigido para `perspective_rh_gl`/`orthographic_rh_gl`, com o intervalo
travado por teste.

### Medido

| Verificação | Resultado |
|---|---|
| `cargo test -p giochi-engine-3d` | **95 testes** (75 lib + 9 layout + 3 GL + 7 integração + 1 doc) |
| `SDL_VIDEODRIVER=offscreen --frames 200` | 200 frames, nenhum erro GL, câmera resolvida por frame |
| GLES 2 pedido com driver a reportar 3.2 | reporta **GLES 2** (a correção da fase 9 vale no desktop) |
| `cargo check --target aarch64` | passa |
| Build cruzado do crate + exemplo para aarch64 | linka, ELF ARM aarch64 |

**Validado no PX30** junto com a fase 11: a câmera resolve o aspect pelo drawable real e
o cubo sai centrado no painel 640×480 (bbox centrada em (322,238), painel em (320,240)).
Um aspect assumido como 16:9 teria deslocado ou cortado o cubo.

## Entregue na fase 9 — Bootstrap 3D (contexto GLES/EGL)

Crate nova `giochi-engine-3d`, paralela ao 2D (ADR-037). Não toca em `sdl2::render`.

- `context/gl_context.rs`: `configure_attributes` (atributos `SDL_GL_*`, que são
  globais do processo e lidos na criação da **janela**), `create` (contexto via
  `SDL_GL_CreateContext` + `glow::Context::from_loader_function`), `swap`,
  `GlesVersion` com detecção pelo string do driver e `GlesVersion::from_env`.
- `context/state.rs`: `GlState` explícito por frame (depth test, cull, front face,
  blend, cor de clear). Regra de ouro 6 da extensão: nada é assumido.
- `render3d/renderer.rs`: `RenderContext3D` com `begin_frame`/`end_frame`,
  `take_gl_error` e `read_pixels` (RGBA8 via `glReadPixels`).
- `math3d/color.rs`: `Color3D` `#[repr(C)]`, 32 bytes, clamp incluindo NaN.
- `examples/cube_demo.rs`: tela azul, fecha com ESC, `--frames N` para execução
  não-interativa (CI e hardware).
- `docs/C_ABI_CONTRACT.md` parte II (§8–§12): tipos 3D completos, versão ABI 2
  especificada, funções da fase 14 declaradas. Escrito **antes** do código, como R11
  exige.
- `docs/3D.md`: guia da fase, tabela de drivers GL, troubleshooting, estado por fase.
- ADR-037 (crate separada, não backend), ADR-038 (GLES 2.0 padrão, 3.0 opt-in),
  ADR-039 (ponteiro opaco de engine no 3D). ADR-005 anotada como superada no 3D.
- Adições **retrocompatíveis** na crate 2D: `Window::new_opengl`, `Window::sdl_window`,
  `Platform::video_subsystem`. Nenhuma assinatura existente mudou.

### Medido

| Verificação | Resultado |
|---|---|
| `SDL_VIDEODRIVER=offscreen` + `--frames 120` | 120 frames, **nenhum erro GL** |
| `SDL_VIDEODRIVER=offscreen` + `GIOCHI_GL_VERSION=3` | contexto GLES 3.0 (Mesa 26.0.8, AMD RX 580) |
| `cargo test -p giochi-engine-3d --lib` | 17 testes |
| `--test context_smoke` (GL real) | 3 testes, incluindo leitura do pixel de clear |
| `--test abi_layout_3d` | 5 testes de layout |
| `SDL_VIDEODRIVER=dummy` | falha descritiva: o driver não tem OpenGL |
| `cargo check --target aarch64` | passa |
| **PX30 real, `--frames 300` (padrão GLES 2)** | `GLES 2 on Mali-G31 (Panfrost)`, 300 frames, **0 erros GL** |
| **PX30 real, `GIOCHI_GL_VERSION=3 --frames 300`** | `GLES 3 on Mali-G31`, 300 frames, 0 erros GL |
| **PX30 real, `--frames 1200`** | 20,57 s = **58,3 fps** |

**Validado em hardware real.** O teste manual que a fase exigia foi feito: a tela
abre, o clear funciona e o swap apresenta no Mali-G31 via KMSDRM, sem erro de GL.

### Bug encontrado no hardware (e corrigido)

Pedir `SDL_GL_CONTEXT_MAJOR_VERSION=2` no KMSDRM do PX30 produzia um contexto
**OpenGL ES 3.1** de qualquer forma — o SDL2 honra o profile mas não a versão nesse
driver. A primeira versão reportava o que o driver dizia, o que quebrava a promessa de
`supports_gles3()`: um jogo que pediu o piso 2.0 podia ver um caminho 3.0 ativar.
Corrigido: **pedido 2.0 → reportado 2.0 sempre**; pedido 3.0 → 3.0 só se o driver
confirmar, senão 2.0 com aviso. Detalhes em `docs/3D.md` §3 e `docs/KMSDRM.md` §8.8.

### Notas de fase

- O driver `dummy` do SDL **não tem GL**; `offscreen` tem a pilha completa. Isso
  decidiu como o CI testa 3D sem GPU: `SDL_VIDEODRIVER=offscreen`.
- `glReadPixels` no CI é o que separa "a chamada foi feita" de "o pixel é aquela
  cor" — a mesma distinção que o `--quadro` faz no 2D.
- Os tamanhos de struct do contrato foram corrigidos contra um compilador C real:
  o primeiro rascunho dizia 92 e 64 para `Transform3D` e `Camera3D`; os valores certos
  são **104** e **116**.

## Entregue na fase 8

- `giochi-engine-lua/src/` em seis módulos: `lib` (módulo `giochi`, `run_file`,
  mapeamento de erros), `app` (`App` + `LuaScene` + flag de quit), `caps`
  (`Gfx`/`InputRef`/`AudioRef`), `handles` (`Texture`/`Sound`/`Music`), `values`
  (conversão de cores e rectângulos) e `keys` (tabelas de teclas/ratos/eixos/botões).
  `#![forbid(unsafe_code)]`.
- Superfície Lua: `giochi.app`, `giochi.quit`, `giochi.keys/mouse/axes/buttons`,
  `app:texture/sound/music/set_volume/set_clear_color/run/step` e as estatísticas;
  `input:*` (teclado, rato, roda, gamepad), `audio:*` (sons, música, volume) e
  `gfx:*` (clear, rect, draw, sprite, camera, screen, texture, size).
- Capacidades por callback (ADR-030): o script só vê o que a engine lhe empresta, e as
  userdata são invalidadas pelo `mlua` quando o callback regressa.
- `Texture` libertado por `Drop` **e** por `:destroy()` (ADR-031); `Sound`/`Music`
  geridos pela app.
- `giochi-demo lua <script> [args...]`, com `arg[0]`/`arg[1..]` na convenção Lua.
- `giochi-engine-lua/examples/mini_game.lua`: space shooter completo, com beep
  sintetizado em WAV temporário (nenhum binário no repositório), flags `--auto`,
  `--frames`, `--lives`, `--ram`, `--spawn`, `--speed`, e uma tabela de resumo
  devolvida ao host.
- `docs/LUA_BINDING.md`, `docs/DECISIONS.md` (ADR-030, ADR-031),
  `docs/ARCHITECTURE.md` §5c, `README.md` com secção "From Lua", `CHANGELOG.md`.
- `ci.yml` corre `mini_game.lua` no job de smoke; `cross-compile.yml` faz o link ARM64
  real; `release.yml` empacota os dois alvos com a ABI C e o `mini_game.lua`.
- Testes: `giochi-engine-lua/tests/lua_smoke.rs` e `tests/mini_game_script.rs`.

## Auditoria final do prompt mestre

Depois da fase 8, o prompt foi reauditado item a item contra o repositório. Astrês
entregas em falta encontradas **e corrigidas** na mesma alteração:

- `FrameClock` era `pub` sem `#[repr(C)]` e sem `_reserved` — violava R1 e R3.
- `SceneManager` tinha `_reserved` mas não `#[repr(C)]` — violava R1.
- `giochi-engine/src/lib.rs` anunciava no doc de topo que as funções ainda faziam
  `todo!("fase N")`, o que deixou de ser verdade desde a fase 5.

E uma lacuna de processo: as regras R1/R3 eram verificadas por revisão. Agora
`giochi-engine/tests/c_shape.rs` verifica-as mecanicamente sobre todo o código-fonte
(ADR-032), incluindo a excepção única e deliberada (`GiochiError`, exigida pela R4).
Verificado por violação provocada: retirar `#[repr(C)]` a `Sprite` e encolher
`RunStats::_reserved` para `[u32; 2]` falham o gate com ficheiro, linha e regra.

Confirmado presente e conforme: os 70 ficheiros da estrutura do prompt (workspace,
8 docs, 3 workflows, árvore `src/`, `cbindgen.toml`, `giochi.h`, os três testes da
capi, `mini_game.lua`); `MAX_FRAME_TIME = 0.25` e `FIXED_TIMESTEP = 1/60`;
`init_sdl()` com os seis hints de KMSDRM documentados; `HandleRegistry` com
`HashMap<u64, Rc<T>>` e contador `AtomicU64`; zero `unwrap()`/`expect()` em código de
biblioteca (só em `#[cfg(test)]`); zero `todo!()`; zero `unsafe` fora da capi, onde
cada bloco tem `// SAFETY:`; nenhuma `pub fn` com generics ou lifetime explícito;
nenhum campo público com `Rc`/`Arc`/`Box`/`String`/`Vec`/`HashMap`.

## Saúde do repositório (verificação de 2026-11-07)

O CI no GitHub **falhava em todos os jobs** desde a fase 6. Causas encontradas e
corrigidas:

1. **Faltavam os headers X11** (`libxext-dev` e o resto do conjunto). O SDL2 `bundled`
   configura o backend X11 em qualquer runner que tenha bibliotecas X11 e falha com
   *"Missing Xext.h, maybe you need to install the libxext-dev"*. Passava localmente
   porque esta máquina tem os headers.
2. **Faltavam os satélites SDL2 no host** (`libsdl2-image/mixer/ttf-dev`): o `bundled`
   só compila o SDL2 core, e o link da `cdylib` falha com `cannot find -lSDL2_mixer`.
   Já estava documentado para ARM64; nunca tinha sido testado em x86_64.
3. **Lista de pacotes duplicada em quatro jobs** — a razão de 1 e 2 passarem
   despercebidos. Substituída por `scripts/install-deps.sh`, uma só lista.
4. **Três workflows tinham sido substituídos por versões reduzidas**, e os commits
   `feat(phase-7)`/`feat(phase-8)` (`git add -A`) levaram-nas consigo: `ci.yml` sem os
   jobs `ffi`/`smoke`/cross-check. Os três foram restaurados e passaram a chamar os
   scripts em vez de duplicarem comandos.
5. **Teste dependente do ambiente**: `api_guide.rs` exigia `INVALID_HANDLE` de
   `play_sound(0, 0)`, mas sem placa de som o mixer devolve `AUDIO` (ADR-021). Passava
   numa máquina com áudio, falhava num runner sem ele.

Também corrigido: `rust-version` declarava **1.75**, que nenhuma combinação das
dependências fixadas satisfaz (`mlua 0.10` exige 1.79; `size_of` no prelude exige 1.80).
Sondado com `cargo +1.79` (falha) e `cargo +1.82` (passa): o piso declarado é agora
**1.82**, com o mesmo número em `clippy.toml` e no README. ADR-033. Efeito imediato: o
clippy passou a sugerir `Result::inspect` (estável desde 1.76) em `read_asset_vec`, que
estava escrito à moda antiga por causa do piso falso.

Depois do primeiro envio, o CI real ficou verde em `ci.yml` (4 jobs) e expôs uma última
armadilha em `cross-compile.yml`: o `ubuntu-latest` já não é 24.04 mas 26.04, e o recipe
multiarch preso a `noble` colide em `libcrypt-dev` (amd64 *Breaks* arm64). Extraído para
`scripts/install-arm64-deps.sh`, que deriva a suite do `/etc/os-release`, com os dois jobs
de índices coincidentes fixados em `ubuntu-24.04`.

**Estado no GitHub (execuções reais, até `6b074b0`):**

| Workflow | Jobs | Resultado |
|---|---|---|
| `ci.yml` | gates, ffi, cross-check, smoke | ✅ verde |
| `cross-compile.yml` | check, link (`ubuntu-24.04`) | ✅ verde, link ARM64 real |
| `release.yml` | build-x86_64, build-aarch64, publish | ✅ verde; execução `42384430385` a partir da tag `v0.1.1` |

Validação: a matriz completa de CI espelhada num contentor `ubuntu:24.04` limpo — fmt,
clippy, build, 209 testes, doc, header, FFI (C + Python), demo, os cinco exemplos e o
`mini_game.lua` — **16/16 passos**, 0 falhas.

## Verificação do artefato `v0.1.1` (2026-11-07)

O workflow cria a release em **rascunho** de propósito (ver `CONTRIBUTING.md`,
"Releasing"): os arquivos só são publicados depois de alguém os executar. O ensaio
abaixo foi feito exatamente para essa revisão, a partir do `.zip` que o
`upload-artifact` gerou na execução `42384430385` — não de uma build local:

```
giochi-engine-x86_64-unknown-linux-gnu.tar.gz   8 578 531 bytes
giochi-engine-aarch64-unknown-linux-gnu.tar.gz  8 430 137 bytes (artefato)
```

Conteúdo do tarball x86_64: `giochi-demo`, `include/giochi.h`, `lib/libgiochi.{so,a}`,
`lua/mini_game.lua`, os oito documentos, `README`/`LICENSE`/`CHANGELOG`/`PROGRESS` e
`assets/` com **os dois formatos** (`player.png`/`player.bmp`, `checker.png`/`checker.bmp`).

Executado depois de extrair, com `SDL_VIDEODRIVER=dummy`:

| Verificação | Resultado |
|---|---|
| `giochi.h` diz a versão | `For version \`0.1.1\` this returns \`0x0000_0101\`` |
| Símbolos `giochi_*` exportados em `libgiochi.so` | 57 |
| `giochi-demo --verify` | 1 textura viva, áudio ativo |
| `giochi-demo lua lua/mini_game.lua --auto --frames=60` | 0 texturas vivas no fim |
| `c_smoke` compilado contra o `include/` e o `lib/` do tarball | `OK (abi 1, engine 0.1.1)` |
| Os mesmos três, **apagando os PNG** (só BMP, como no console) | todos passam |

O último item é o que valida a ADR-036 de ponta a ponta: o artefato publicado continua
a funcionar num alvo sem decoder PNG.


## Validação em hardware real (2026-11-07)

Primeira execução numa consola de verdade: **Rockchip PX30** portátil, Buildroot
2024.02, kernel 6.12, aarch64, painel DSI 640x480, glibc 2.38, sem X11 e sem Wayland,
964 MB de RAM, CPU ARMv8.

Quatro bugs de portabilidade que nem o CI nem a suíte de desktop podiam ter apanhado, mais
uma lacuna que o próprio teste revelou — a do item 5, que só aparece quando se tenta
correr o *repositório* no aparelho em vez de um binário preparado à mão:

1. **`libSDL2_image` sem codecs.** Nessa imagem a biblioteca liga apenas `libSDL2`,
   `libm` e `libc`: PNG e JPEG são stubs "not supported". Como `IMG_Init` falha quando
   *qualquer* flag pedida está indisponível, pedir `PNG | JPG` fazia a engine declarar
   todo o subsistema morto — apesar de BMP, TGA, PNM e QOI não precisarem de flag
   nenhuma. Agora abre-se sem flags e cada codec opcional é sondado em separado, com um
   aviso por formato em falta (ADR-034).
2. **KMSDRM é fullscreen-only e o log mentia.** Pedir 1280x720 num painel de 640x480
   abre 640x480, sem erro e sem escala; o arranque imprimia o tamanho *configurado*.
   Agora reporta o drawable real e escreve `requested WxH, backend opened WxH` quando
   diferem (ADR-035).
3. **O nome do driver é `KMSDRM`, em maiúsculas** (`x11` e `wayland` são minúsculas), pelo
   que o natural `strcmp(driver, "kmsdrm")` nunca casava numa consola — e o erro era
   invisível no desktop. Documentado; o smoke test C compara sem distinguir maiúsculas.
4. **O cross ARM64 com sysroot vazava pacotes do host.** Duas omissões independentes: o
   toolchain CMake definia `CMAKE_SYSROOT` mas não `CMAKE_FIND_ROOT_PATH`, e o pkg-config
   continuava a responder com `.pc` x86_64 do host, pelo que o SDL2 activava
   X11/Wayland/EGL/PulseAudio/sndio e o linker aarch64 recebia sonames do host. Ambos
   corrigidos (`cmake/aarch64-linux-toolchain.cmake`, `scripts/build-aarch64.sh`).
5. **Os assets do repositório não corriam no alvo.** `assets/` só tinha PNG, e nessa
   imagem não há decoder PNG: um `git clone` fresco não conseguia correr o próprio demo
   no aparelho. O teste em hardware só passou porque um BMP convertido à mão foi
   enviado **com o nome `.png`**, que a auto-detecção de formato aceitava por acidente.
   Agora cada asset existe em duas versões, PNG e BMP, com os mesmos pixels, e o demo e
   o `mini_game.lua` caem para o BMP quando o PNG falha (ADR-036). O
   `scripts/png-to-bmp.py` regenera os pares e o `tests/asset_formats.rs` falha o CI
   quando um deles fica desactualizado.

Duas armadilhas de operação, ambas registadas em `docs/KMSDRM.md` §8:

- a consola arranca no seu próprio launcher, que detém `/dev/dri/card0` durante toda a
  vida — a mensagem "outro processo detém DRM master" **não** significa só "pare o X".
  Libertar exige tornar o launcher não-executável (o supervisor respeita `[ -x ]`) e
  depois sinalizar `giochi-init`;
- o supervisor desiste em definitivo após 5 falhas em 60 s e estaciona num
  `sleep 3600`: um binário de teste que rebente cinco vezes deixa o ecrã preto sem
  recuperação a não ser sinalizar `giochi-init`.

**Medições nesse dispositivo** (build ARM64 de release, 640x480, vsync desligado):

| Medição | Resultado |
|---|---|
| `giochi-demo --frames 300` | 59,4 fps, 303 passos |
| `giochi-demo lua mini_game.lua --auto --frames 1200` | 59,5 fps, 16 pontos, **0 texturas vivas** |
| Memória residente (`VmRSS`) | 21,9 MB (`VmPeak` 181 MB) |
| Consumidor C (`c_smoke`) | `OK (abi 1, engine 0.1.x)` |
| Áudio | disponível (ALSA, `/dev/snd/pcmC0D0p`) |
| Gamepad | detetado (`r36s_Gamepad`) |

O regresso a zero texturas depois de 1200 frames de jogo é a prova de não-fuga: o binding
Lua liberta texturas no `Drop` e o registo confirma que nada ficou para trás. A build
ARM64 exige no máximo `GLIBC_2.35`, compatível com os 2.38 do dispositivo.

## Roadmap

As oito fases do prompt mestre estão completas. Trabalho futuro, por ordem de valor:

1. **Texto e fontes** — `GiochiFont` existe na ABI v1 apenas como `typedef` reservado;
   TTF já está na árvore via `sdl2` feature `ttf`. Seria a próxima adição natural (HUD
   legível em vez de barras).
2. **Pilha de cenas na ABI** — hoje `giochi_engine_run_scene` deixa a pilha vazia no
   fim; `push`/`pop` (menus, pausa) exigiriam `giochi_scene_push`/`pop` e uma regra
   para `on_enter`/`on_exit` com mais de uma cena viva.
3. **`giochi-engine-3d`** — crate separada em EGL + GLES, nunca um modo deste renderer
   (ADR-005).
4. **Empacotamento** — receita de deploy para consola (rootfs mínimo com
   `libdrm`/`libgbm`/`libEGL` e os satélites SDL2), hoje descrita em `docs/KMSDRM.md`
   §5 mas não automatizada.

## Bloqueios / pendências

- **Fases 0–15 concluídas.** O plano mestre (0–14) está completo; a extensão de
  performance já entregou a fase 15 e tem as fases 16–18 por fazer.
- **Fase 15 validada no PX30 (2026-11-08).** O aparelho respondeu por SSH; a baseline
  2D a 640x480, os contadores 3D e o `mini_fps` foram medidos com o launcher
  desativado/restaurado e o binário em `/tmp`. Ver `docs/PERF_LOG.md`.
- **O aparelho em `10.55.0.2` lê bateria a 0 % / 0,018 V**, mas está a correr do
  carregador (`online=1`). A campanha de testes completa correu nesse estado a pedido do
  utilizador, sem incidente: os três binários 3D e os dois consumidores C terminaram com
  código 0. A leitura de 0,018 V não é uma tensão de célula — é o que o `rk817` reporta
  quando não consegue medir. Tratar como **sem bateria, apenas com a fonte**: desligar o
  cabo durante uma sessão continua a ser o cenário que apaga o rootfs.
- ~~C ABI 3D validada em x86_64 mas ainda não no PX30.~~ **Resolvido:** `c_smoke` e
  `c_smoke_3d` correram no Mali-G31 (ver a secção de validação acima), a par do demo, do
  jogo Lua, dos três exemplos 3D e do `ball_balance`.
- Nenhum bloqueio de gate.
- **`ball_balance` está no aparelho e validado no Mali-G31.** Os três exemplos 3D
  estão em `/opt/giochi/bin/` e correram no hardware: `cube_demo`, `mini_fps` (com
  Phong) e `ball_balance` (240 frames, 0 erros GL, p50 1,07 ms). Ver a secção de
  validação acima.
  **Cuidado ao repetir:** a bateria estava a 8 % com o carregador `online=0` (o
  USB-ethernet dá dados e não carrega). O aparelho esteve 55 min estável a 3,75 V, o
  que chega para um deploy, mas o rootfs **não sobrevive a um corte de energia**. Por
  isso `scripts/hardware-check.sh` passou a ler a bateria **antes** de escrever na
  flash e recusa correr abaixo de 5 % ou abaixo do `voltage_min_design`; há um
  `--force-low-battery` para quando for uma decisão consciente. A sequência completa é
  `scripts/hardware-check.sh --host root@10.55.0.2 --sysroot /tmp/r35s-sysroot
  --skip-build`.
- **PX30 acessível de novo (13:30).** O acesso voltou; fases 10 e 11 validadas no
  Mali-G31 (ver as secções das fases). Nota operacional: o aparelho tinha perdido
  `/opt/giochi` e o `authorized_keys`, ou seja o rootfs não sobrevive a um corte de
  energia — o deploy precisa de ser refeito a cada reset. O *registro* histórico segue
  abaixo.
- **PX30 inacessível (2026-11-07, tarde) — confirmado de novo às 13:00.** O adaptador
  USB-ethernet voltou (`enx0247494f4348`, 10.55.0.1/24) e o aparelho responde a ping,
  mas `ssh` oferece a chave e o servidor **rejeita**: `Permission denied (publickey,
  password, keyboard-interactive)`. A chave de host também mudou
  (`SHA256:dxsN4ork...` agora). Só a porta 22 está aberta; não há consola série (o
  adaptador CH341 desapareceu do `lsusb`). Recuperação exige acesso físico.
  Contexto original: Depois de a bateria esgotar e voltar, o
  aparelho regenerou a chave de host SSH e perdeu as chaves autorizadas:
  `Permission denied (publickey,password,keyboard-interactive)`. Antes disso a mesma
  unidade tinha aceitado a chave sem intervenção, então isto indica reflash do rootfs
  (ou um rootfs em tmpfs que não sobreviveu ao corte de energia). Consequência: a
  fase 10 está validada em GL real no desktop (`SDL_VIDEODRIVER=offscreen`, Mesa/EGL)
  mas **não no Mali-G31**. Recuperar exige acesso físico: reinstalar a chave pública
  em `/root/.ssh/authorized_keys` pela consola série, ou reflashar. A fase 9 tinha sido
  validada no hardware antes da queda e continua registada acima.
- CMake 4.2.3 × `cmake_minimum_required(VERSION 3.0.x)` do SDL2 vendorizado:
  workaround em `.cargo/config.toml` (ADR-014).
- `sdl2` compila com `unsafe_textures` (ADR-017); um único canvas por processo
  (ADR-018).
- O caminho "ao vivo" do gamepad não é exercitável sem hardware (ADR-020).
- Nesta máquina de desenvolvimento o `kmsdrm` não inicializa (sessão gráfica detém DRM
  master) — caso coberto pelo fallback do ADR-015. O caminho KMSDRM real está agora
  **provado em hardware** (PX30, secção acima); o mixer também foi verificado com placa
  de som real.
- `SceneTransition::Replace`/`Push` não podem ser aplicados pelo engine (o enum não
  carrega payload); a troca de cena é feita por `Engine::push_scene`/
  `replace_scene`. Documentado no ADR-025.
- O cross ARM64 **com link** exige os satélites SDL2 para aarch64
  (`libSDL2_image`/`libSDL2_mixer`/`libSDL2_ttf`): o `bundled` do crate `sdl2`
  compila só o SDL2 core. Nesta máquina eles não existem, então o gate da fase
  continua sendo `cargo check` e o link é verificado no CI (receita multiarch) e em
  container limpo. ADR-027.
- Até a fase 6 o alvo de produção não linkava (`cargo check` não linka): faltava o
  linker no `.cargo/config.toml` **e** os satélites ARM64. Corrigido; o link é
  verificado pelo job `link` do `cross-compile.yml` e pelo `build-aarch64` da release.
- `giochi.h` é gerado pelo `cbindgen` 0.27: quem não o tiver instalado vê o gate do
  header ser saltado em `scripts/gates.sh`, mas o CI falha se estiver desatualizado.
- A ABI v1 não expõe pilha de cenas: `giochi_engine_run_scene` deixa a pilha vazia no
  fim, pelo que cada handle equivale a uma cena ativa. `push`/`pop`/`replace` ficam
  para uma revisão futura da ABI.
- Uma app por processo (o engine é singleton, ADR-012). A camada Lua deteta a segunda
  tentativa com uma mensagem clara em vez do erro do `EventPump` do SDL.
- Em Lua, `Sound`/`Music` vivem até a app os destruir ou até ao fim do processo: o
  mixer pertence ao engine e não é alcançável num finalizador do GC (ADR-031).

## Notas de arquitetura

- `src/error.rs` não estava na estrutura original do prompt; módulo de topo para não
  violar as regras de dependência (ADR-011).
- `EngineConfig.title` é `[u8; 64]` (ADR-007); `KeyCode`/`MouseButton`/
  `GamepadAxis`/`GamepadButton` são `u32` com valores SDL (ADR-009); ABI v1
  singleton (ADR-012); wrappers públicos têm `_reserved` (ADR-013).
- Ordem obrigatória por frame: `poll_events()` → `input.update(&events)` →
  `game_loop.advance()` → `scene.update()` → `clear` → `scene.render()` →
  `present()` → `transition()` → `sleep`.
- `Engine` é o único dono de `Platform`/`RenderContext`/`AudioSystem`/`Input`/
  `SceneManager`; cenas recebem empréstimos por parâmetro e nunca guardam nada
  (ADR-024). O `Drop` do `Engine` limpa cenas, áudio, cache e texturas.
- `render` não conhece `scene` (a dependência é `core::engine` → `scene` →
  `render`/`input`/`audio`); `core` não importa `sdl2`; `math` não depende de
  módulos internos; `handle_registry` é `pub(crate)`.
- A capi não conhece `sdl2`: fala apenas com `giochi-engine`, e é a única crate do
  workspace com `unsafe`, com `// SAFETY:` em cada bloco. O core e a camada Lua são
  `#![forbid(unsafe_code)]`.
- A camada Lua usa `mlua::Lua::scope` para emprestar os subsistemas (ADR-030): é a
  versão segura da mesma regra que a capi implementa com ponteiros (ADR-028).
