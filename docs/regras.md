# Regras de engenharia adotadas

Este repositório adota as **doze regras de engenharia** do projeto GIOCHI-SYSTEM.

- Documento base: <https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/blob/main/docs/regras-para-outras-equipes.md>
- Commit adotado: `7eef035797aecd7c643defb7ad66b9c8c3688009` (2026-11-27)
- Recorte específico da engine: <https://github.com/xtrempkch-droid/GIOCHI-SYSTEM/blob/7eef035797aecd7c643defb7ad66b9c8c3688009/docs/issues-para-outros-repos/REGRAS-ENGINE.md>

O documento base é a fonte da verdade. Esta página registra **o que muda na
GIOCHI-ENGINE-3D** quando cada regra é aplicada ao que este repositório mede e publica.

## As doze regras, em uma linha

| # | Regra | Consequência neste repositório |
|---|---|---|
| R1 | Medir antes de afirmar | Número de FPS, memória ou capacidade só entra em README/docs com o aparelho, o commit da imagem e o comando que o produziu |
| R2 | Verde não é correto | `cargo test`/CI verdes não substituem o teste que pergunta a coisa certa; ver R11 |
| R3 | Pergunte pela consequência, não pelo indireto | "Abriu o dispositivo" não é "saiu som"; "criou o contexto" não é "renderizou na GPU" |
| R4 | Teste que pergunta a coisa errada é pior que teste nenhum | O caso negativo de GPU reprova `softpipe`/`swrast`/`llvmpipe` |
| R5 | "Não existe" e "existe desligado" dão o mesmo sintoma | Feature/flag não ligada é reportada como desligada, nunca como ausente |
| R6 | Uma fonte da verdade, ou duas que divergem | `docs/C_ABI_CONTRACT.md` + `giochi.h` gerado; `docs/DECISIONS.md` + ADRs |
| R7 | Repositório alheio é somente leitura | O GIOCHI-SYSTEM é citado por commit, nunca editado daqui |
| R8 | Licença antes de recurso | Dependência nova entra com licença verificada e registrada |
| R9 | Não confie no relatório: reproduza | O número publicado tem comando reproduzível em `scripts/` |
| R10 | Registre o que NÃO foi medido | `docs/PERF_LOG.md` e as issues mantêm a lista do que falta medir |
| R11 | Meça no aparelho, não no desktop | R35S (RK3326/Mali-G31) é o pior caso; desktop mente na direção permissiva |
| R12 | Estado que sobra mente sobre a próxima execução | Testes limpam o que criam; o hardware-check devolve a tela como encontrou |

## O que já foi medido neste alvo

Os números abaixo vieram do documento base e são a referência para qualquer
afirmação de capacidade. Eles **não** são estimativas deste repositório.

```text
GL_RENDERER        = Mali-G31 (Panfrost)
GL_VERSION         = OpenGL ES 3.1 Mesa 24.0.0
GLSL_VERSION       = OpenGL ES GLSL ES 3.10
GL_OES_geometry_shader     = NÃO
GL_OES_tessellation_shader = NÃO
GL_OES_texture_float       = SIM
```

Imagem medida: Mesa/panfrost, commit de 06/11/2026, no R35S.

| Aparelho | CPU | GPU | RAM |
|---|---|---|---|
| R35S | RK3326, 4× Cortex-A35 @ 1,3 GHz | Mali-G31 MP2 | 981 MiB |
| X55 / X35H | RK3566, 4× Cortex-A55 | Mali-G52 MP2 | ~2 GB |

Orçamento medido com o mesmo binário, governors fixados (08/11/2026):

| Medida | R35S (G31) | X55 (G52) | Razão |
|---|---:|---:|---:|
| fill 640×480 | 192 Mpix/s | 568 Mpix/s | 2,96× |
| alu fragment | 8,90 GFLOP/s | 28,9 GFLOP/s | 3,25× |
| many_draws (4000) | 49,0 kdraws/s | 90,7 kdraws/s | 1,85× |

No R35S, 4000 draws pequenos por quadro dão teto de ~12 fps **com a GPU ociosa**.
Otimizar shader não move esse número; batching move. É por isso que o caminho de
instancing e o batching estático existem antes de qualquer promessa de FPS.

## Regras aplicadas ao código

### GPU: ler `GL_RENDERER`, nunca só `GL_VERSION`

`GL_VERSION` é idêntica com panfrost e com `softpipe`:

```text
com panfrost:  GL_RENDERER = Mali-G31 (Panfrost)   GL_VERSION = OpenGL ES 3.1 Mesa 24.0.0
sem panfrost:  GL_RENDERER = softpipe              GL_VERSION = OpenGL ES 3.1 Mesa 24.0.0
```

- `GlContext::adapter()` guarda `GL_RENDERER` + `GL_VENDOR` e é o que os logs e o
  `gpu_info` imprimem.
- `GlContext::is_software_renderer()` reconhece `softpipe`, `swrast`, `llvmpipe`,
  `softgl` e `software`; o **caso negativo** está em teste.
- `scripts/hardware-check.sh` reprova a execução quando o renderer é de software.
  "O contexto abriu" não é prova de que a GPU está sendo usada.
- `GIOCHI_STRICT_GPU=1` transforma o renderer de software em erro de criação de
  contexto; sem a variável ele continua sendo um aviso alto, porque CI headless
  precisa de `softpipe` para rodar os testes de pixel.

### Áudio: "abriu o dispositivo" não é "saiu som"

A prova de áudio é o PCM em `state: RUNNING` com o `owner_pid` do processo que
toca, **pela via do SDL2** (`SDL_GetCurrentAudioDriver()` → `alsa`). Neste
repositório:

- `GIOCHI_AUDIO=silent` desliga o subsistema de áudio por ambiente (CI/QEMU).
- `scripts/hardware-check.sh` mede o driver de áudio atual e o PCM, em vez de
  aceitar "mixer inicializado" como prova.
- O modo silencioso continua sendo um estado explícito: carregar/tocar som
  retorna erro, e não finge sucesso.

### ADR-034: quando o contorno de imagem pode sair

O contorno existe porque `IMG_Init(IMG_INIT_PNG | IMG_INIT_JPG)` é tudo-ou-nada.
Ele **não** sai apenas porque a flag responde sim. A condição registrada é:

- a imagem do Giochi OS passar a trazer `libSDL2_image` que decodifique PNG **e**
  JPEG pela via do próprio SDL2; e
- o teste de consequência passar: `IMG_Load_RW` de um PNG 1×1 (e de um JPEG 1×1)
  retorna superfície não nula, **sem** sondar `IMG_INIT_*`; e
- o marcador de implementação for o `stb_image` embutido (`stbi_`), não a
  presença de `libpng`/`libjpeg` no ELF.

Data de revisão: **2027-03-31**. Antes dela, o contorno fica. Depois dela, a
revisão remove a sondagem por formato e a ADR-034 é substituída por uma ADR nova
(as decisões são append-only; a ADR antiga não é reescrita). O teste de 1×1 é o
que autoriza a remoção — não a flag, não o empacotamento, não a versão do
`libSDL2_image`.

O teste está implementado e roda no `scripts/hardware-check.sh`:

```text
cargo run -p giochi-engine --example image_probe
image_probe: libSDL2_image 2.8.4
image_probe: PNG 1x1 decoded (1x1)
image_probe: JPEG 1x1 decoded (1x1)
```

Ele carrega os dois bytes por `IMG_Load_RW` com `IMG_Init(0)` e **não** pergunta
por `IMG_INIT_*`. O `hardware-check.sh` também imprime `stbi_symbols=` do
`libSDL2_image` do aparelho: a presença de `stbi_` é o marcador de que o decoder é
o embutido, e não `libpng`/`libjpeg` do ELF.

### Memória e draws por quadro

Antes de publicar qualquer número de FPS de uma cena aberta, medir no R35S:

- RSS do processo (`VmHWM` em `/proc/<pid>/status`);
- draws por quadro (contadores do renderer 3D / `FrameStats::draw_calls`);
- objetos descartados pelo frustum culling (`frame_culled_draws`).

`scripts/hardware-check.sh` coleta esses três números e os imprime no relatório.
O que não foi medido fica registrado como não medido (R10).

## Checklist de fim de tarefa

1. O número que eu publiquei tem aparelho, imagem (commit) e comando?
2. O teste pergunta a consequência (pixel, som, ELF) ou só o indireto (flag, init)?
3. Existe um caso negativo que reprova quando o caminho alternativo assume?
4. O que não deu para medir está escrito como não medido?
5. `scripts/gates.sh`, `scripts/ffi-smoke.sh` e `scripts/gen-header.sh --check`
   passam?
