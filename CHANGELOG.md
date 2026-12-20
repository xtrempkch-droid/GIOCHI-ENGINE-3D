# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres
to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Adicionado — primitivas `cylinder` e `cone` (cena, motor 3D, editor e racer)

O editor criava cubos, esferas e planos; uma cena precisava de mais formas para nascer
sem importar modelos. `Primitive` ganha `Cylinder { radius, height, segments }` e
`Cone { radius, height, segments }`, ambos de pé no eixo Y e centrados na origem:

- `giochi-engine-3d` gera os dois (`mesh::primitives::{cylinder, cone}`) e o renderer
  ganha `create_cylinder_mesh`/`create_cone_mesh`. O formato de cena aceita as duas
  `kind`s com defaults (`radius` 0.5, `height` 1.0, `segments` 24), por isso uma cena
  escrita à mão com só `{"kind": "cylinder"}` carrega.
- O editor lista as duas no menu de criar (hierarquia e Edit > Create) e o inspector
  edita radius/height/segments; o preview 3D (play-in-editor) desenha-as.
- O racer reconhece-as como cenário (`DrawShape::Primitive`) e usa uma cápsula como
  colisor, a forma sólida mais próxima do cilindro.

### Adicionado — showcase de materiais no editor (criar em qualidade "estúdio")

O menu de criar ganha dois objetos compostos, por detrás de `Edit > Create`:

- **Material Sphere (4 quadrants).** Uma esfera dividida em quatro quartos com
  **seams duros**: metal escovado escuro (metallic 0.9, roughness 0.28), trama de juta,
  linho claro e madeira com veios e fissuras. A nova primitiva
  `Primitive::SphereQuadrant` fecha os quatro quartos numa esfera sem fendas, e o
  formato de cena guarda o quadrante (`top_left`, `top_right`, …). Com um projeto
  aberto, o editor gera as quatro **texturas procedurais** (metal escovado com riscos,
  trama fio-a-fio, linho salpicado, madeira com anéis/veios/fissuras — 256×256,
  determinísticas, escritas como BMP) em `assets/textures/procedural/` e liga-as aos
  materiais; sem projeto, a mesma cena nasce com cores lisas e a barra de estado diz
  porquê. Cada quadrante leva o **clearcoat** do spec (weight 1.0, roughness 0.04,
  ior 1.52) e o metal ganha **anisotropia** 0.6.
- **Droplet Sphere.** Uma esfera com 22 gotas tipo vidro espalhadas por uma
  distribuição de Fibonacci (metade junto ao equador, metade no topo), embutidas na
  superfície e com **transmissão** dielétrica (`transmission` 1.0, `ior` 1.33 — água) e
  reflexão refractada pelo ambiente de estúdio.

Os dois nascem como um grupo com filhos, selecionados, e são **um** passo de undo.

### Adicionado — shader de estúdio (clearcoat, transmissão, anisotropia)

O que estava "para um shader futuro" chegou, dentro do que GLES 2.0 e um Mali permitem:

- `BuiltinShader::Studio` (`shaders/studio.vert`/`studio.frag`) = Phong-lite + um
  segundo lóbulo especular de **clearcoat** com o seu próprio Fresnel
  (`((n−1)/(n+1))²`), **transmissão** que refracta um ambiente de estúdio procedural
  através do corpo (com fallback para a reflexão na reflexão interna total) e
  **anisotropia** que estica o brilho ao longo da tangente — o metal escovado.
- O **ambiente de estúdio** é uma função no shader: gradiente vertical com duas
  *softboxes* (smoothstep), amostrado pelo vector de reflexão. Não precisa de HDRI nem
  de render target.
- `Shading` (em `render3d`) é uma struct só de Rust ao lado de `Material`: o
  `#[repr(C)]` de 96 bytes e a ABI C ficam intactos. `MaterialDesc` no formato de cena
  ganha `clearcoat { enabled, weight, roughness, ior }`, `transmission`, `ior` e
  `anisotropy`, todos com `serde(default)` — uma cena antiga carrega com as extensões
  desligadas.
- `RenderContext3D::draw_mesh_shaded(mesh, shader, textura_opcional, model, camera,
  Surface::new(&material, &shading))` desenha com o shader de estúdio (`Surface` agrupa o
  `Material` e o `Shading` para a chamada ficar dentro do orçamento de argumentos); o
  inspector do editor edita os quatro campos novos; o preview 3D usa o `Studio` para
  materiais com extensões e mantém os caminhos Phong/textured para os restantes.
- Testes: `tests/studio_shading.rs` (4 testes GL: clearcoat+anisotropia, gota
  transmissiva, textura ligada, handle inválido), `material`/`scene`/`shader` de
  unidade (Shading, clamp, Fresnel, round-trip, fallback de cena antiga, uniformes do
  shader).

O shader texturizado (`BuiltinShader::Textured`) passou do flat fixo para o mesmo
Phong-lite do material (specular, roughness/shininess, metallic, emissive, fog), e
`draw_mesh_textured` agora recebe um `Material` — a diferença entre um tecido que
parece uma imagem e um tecido que parece tecido é o highlight. O preview 3D desenha
texturas de cena (com fallback para cor lisa quando o ficheiro falta) e um **estúdio
procedural**: fundo com gradiente radial e chão com sombra de contacto suave, ambos
gerados e dimensionados pelos bounds da cena.

### Corrigido — atalhos duplicados no menu (editor)

`Play  F5`, `Duplicate  Ctrl+D` e `Delete  Del` escreviam o atalho no próprio rótulo
**e** na coluna de atalho do egui, mostrando `F5`/`Ctrl+D`/`Del` duas vezes. Os rótulos
ficam só com o nome; a coluna continua a mostrar o atalho.

### Corrigido — `create_showcase` não inseria os nós na cena

Os builders do showcase devolviam nós com id `0` (reservado); `insert_node` recusava-os e
o erro era descartado, por isso `Edit > Create > Material Sphere` / `Droplet Sphere` não
acrescentava nada. Agora o grupo é inserido primeiro por `add_node` (que atribui o id) e
os filhos são ligados a ele; o teste GL do preview (`play_render`) desenha os dois
objetos pelo studio shader e dois testes de unidade guardam a inserção e o undo/redo.

### Adicionado — editor: clipboard, snap, espaço local, renomear e procura na hierarquia

O `giochi-editor` ganha o lote de gestos que qualquer editor 3D maduro (Godot, Unity,
Blender) tem e que faltava:

- **Copiar / cortar / colar** (`Ctrl+C`, `Ctrl+X`, `Ctrl+V`): o clipboard interno guarda
  subárvores inteiras em ordem de documento; colar atribui ids novos e nomes únicos, torna as
  raízes copiadas raízes da cena (deslocadas uma unidade em X e Z) e é **um** passo de undo.
  `Ctrl+A` seleciona todos os nós.
- **Snap** (grelha): segurar `Ctrl` durante um arrasto arredonda a posição a 0,5 unidades, o
  ângulo a 15° e a escala a 0,1 (o fator nunca colapsa a zero); o botão `Snap` na barra do
  viewport e `View > Snap to grid` ligam-no sem modificador. A barra de estado do viewport
  mostra `snap` quando está ativo.
- **Espaço local / mundo nos gizmos** (`X` ou o botão `World`/`Local` na barra): translação e
  rotação passam a usar os eixos do próprio nó quando em `Local`; a escala continua sempre
  local. A geometria do gizmo, o pick e o arrasto usam a mesma direção
  (`GizmoGeometry::axis_dir`), por isso o que se desenha é o que se agarra.
- **Renomear**: o menu de contexto da hierarquia ganha `Rename…`, que abre um modal com
  Enter/Esc e grava como `SetNode` (um passo de undo); o nome no topo do inspector é agora um
  campo editável.
- **Enquadrar a seleção** (`F` ou `View > Frame Selection`): enquadra os bounds de todos os
  nós selecionados, ou a cena inteira quando nada está selecionado.
- **Procura na hierarquia**: um campo de pesquisa no topo do painel filtra por nome
  (substring, sem distinguir maiúsculas) mantendo os ancestrais que dão acesso aos resultados.
- O prompt de renomear é modal como o de sair: enquanto está aberto, `Delete`, `W` e `Ctrl+Z`
  não chegam à cena, e `Esc` cancela o prompt em vez de fechar o editor.

Testes novos: `snap` (4), `gizmo` (eixo local), hierarquia (filtro), `editor_state`
(copy/paste/cut, select all/frame, rename, toggles) e `lib` (atalhos, snap no arrasto com
Ctrl, arrasto em espaço local, rename a bloquear atalhos).

## [0.5.9] — 2026-12-13

**ABI C 8**, sem símbolos novos: a adição é só de Rust. `giochi_engine_version()`
responde `0x0005_0009`.

### Adicionado — `GlContext` a partir de uma janela SDL do chamador (issue #29)

Um app que já é dono do `sdl2::video::Window` — o launcher, com o seu próprio
`SDL_Renderer` — não conseguia criar o contexto 3D: `giochi_engine::Window` possui a
janela e `into_parts` é `pub(crate)`.

```rust
context::configure_attributes(&platform, GlesVersion::Gles2)?;   // antes da janela
let window = platform.video_subsystem().window("c", 1280, 720).opengl().build()?;
let gl = context::create_from_sdl(&window)?;                     // sem giochi_engine::Window
```

`create` e `create_with_presentation_mode` passam a delegar nos novos
`create_from_sdl` / `create_from_sdl_with_presentation_mode`, que recebem
`&sdl2::video::Window`. Nada muda para quem já usava o `Window` do motor: os
construtores antigos continuam com a mesma assinatura.

A janela tem de ter sido criada com `.opengl()`, porque os atributos `SDL_GL_*` são
process-global e lidos na criação da janela; sem o flag o SDL recusa e a mensagem diz
porquê. Um teste cobre as duas metades: a janela criada pelo chamador produz um
contexto e um `RenderContext3D` usável, e uma janela sem o flag falha com mensagem que
nomeia GL.

Coexistir com um pintor 2D na **mesma** janela não é suportado e não passa a ser: o
arranjo da issue #29 é desenhar o 3D num FBO, ler com `read_pixels` e apresentar como
textura no pintor. O doc-comment diz isso onde o chamador o lê.

Nada por enquanto. O conteúdo anterior deste bloco foi liberado em 0.5.8.

## [0.5.8] — 2026-12-13

A 0.5.7 foi publicada como release de binários, mas o crate não pôde ser publicado: o
commit da tag continha um ficheiro vazio acidental (`giochi-engine/src/utils*`, criado por
um `touch` com glob) e o `cargo package` recusa nomes com `*`. O ficheiro foi removido em
`bc907ad`; como o conteúdo do crate tem de bater com a tag, a versão sobe em vez de mover
uma tag publicada. Nada mais muda em relação à 0.5.7.

**ABI C 8.** É o primeiro release que muda o layout de uma struct `#[repr(C)]`
pública desde a v2: `GiochiVertex3D` cresce de 40 para 48 bytes para carregar dados de
skinning. Nenhuma assinatura existente mudou; a versão sobe porque o *stride* do array
faz parte do contrato. `giochi_engine_version()` responde `0x0005_0007`.

### Adicionado — skinning glTF de até 32 ossos (ABI 8, issue #19 §2.2)

**`GiochiVertex3D` cresce de 40 para 48 bytes**: `joints[4]` e `weights[4]` (`u8`) entram
antes do `_reserved[2]`, que continua. **Pesos todos zero significam "não skinned"** — é
o que faz um consumidor escrito para a ABI 7, que zerava a struct inteira, continuar a
desenhar exatamente como antes em vez de colar todos os vértices ao osso 0.

- `mesh::SkinVertex` (8 bytes, `u8x4` + `u8x4`) num **VBO separado**, sem crescer
  `Vertex`: uma malha estática continua com 32 bytes por vértice e não paga buffer que
  nunca usa. Atributos 7 (joints) e 8 (weights); os pesos vão normalizados na GPU.
- `skinned.vert`: `u_bones[32]` e `u_skinned`. O GLSL ES 1.00 não indexa array de
  uniformes com valor de atributo, portanto `bone_matrix()` percorre o array com limites
  constantes — e um índice acima de 31 cai no identity em vez de ler fora.
- `GIOCHI_SHADER_SKINNED` (3) e `giochi_renderer3d_draw_mesh_skinned(engine, mesh,
  shader, model, camera, color, bones, bone_count)`. O `GiochiMat4` passa a existir no
  header só para o array de ossos; o motor continua a compor modelo e câmara.
- `Mesh::from_parts_skinned`, `RenderContext3D::{create_mesh_skinned,
  create_mesh_parts_skinned, draw_mesh_skinned}`.
- `gltf_loader` lê `JOINTS_0`/`WEIGHTS_0`, recusa um osso acima do limite com mensagem
  que nomeia o vértice, e `load_gltf_merged` concatena os dados de skin na mesma ordem dos
  vértices — uma primitiva sem skin contribui vértices rígidos, para que nenhum influence
  se desloque para o vértice errado.

**32 ossos** custam 128 vectores de uniforme de vértice; o R35S reporta 4088. O limite é
conservador para caber também num GLES 2.0 que reporte o mínimo de 128 da especificação.

### Adicionado — `pure-rust-codecs` (issue #19 §2.3)

`giochi-engine` descodifica PNG/JPEG/BMP com o crate `image` em vez de SDL2_image, para um
sysroot de Buildroot não precisar de `libsdl2-image`:

```bash
cargo build -p giochi-engine --no-default-features --features sdl2-system,pure-rust-codecs
```

- `image` está **pinado em `=0.25.9`**: é a última versão cujo MSRV declarado é **1.85**,
  abaixo do piso de 1.86 do crate. A 0.25.10 declara 1.88 e elevaria o piso — o gate de
  MSRV passa a verificar esta combinação de features.
- Um único `render::decode` serve os três caminhos (SDL2_image, `image`, nenhum), com o
  terceiro a devolver erro nomeando as features em vez de falhar a compilar.
  `sdl2-image` ganha quando os dois estão ligados, porque features do cargo são aditivas e
  dois builds do mesmo conjunto têm de ser idênticos.
- `sdl2/image` deixou de ser incondicional no workspace; cada crate o liga pela feature
  `sdl2-image`, que está no `default` de todos — nada muda para quem não pede nada.
- `giochi-engine-3d` mantém SDL2_image: o carregador de texturas 3D usa-o e portá-lo não
  fazia parte do item. O gate de MSRV cobre a combinação.

### Adicionado — sub-malhas num único `GpuMesh` (issue #19 §2.2)

O item da issue que é explicitamente ABI-neutro. `Mesh::from_parts` funde a geometria de
vários materiais num só VBO/EBO e regista as fronteiras como `SubMesh { index_offset,
index_count, material_index }` (`#[repr(C)]`, `u32` no índice de material — `usize` não
tem tipo C). `Mesh::draw_submesh` desenha uma fatia; `Mesh::submeshes` lista-as.

- `RenderContext3D::load_gltf_merged` / `load_obj_merged` devolvem `MergedLoaded { mesh,
  materials }`: **um** upload, **um** handle, **uma** bounding sphere, em vez de um handle
  por material que o chamador tem de manter em passo. As variantes por-primitiva
  (`load_gltf_meshes`, `load_obj_meshes`) ficam como estavam.
- `RenderContext3D::create_mesh_parts` e `mesh_submeshes`. A reparação de normais corre
  **por parte**, antes da fusão: depois de concatenar, o enrolamento de uma parte decidiria
  as normais de outra.
- As fatias ladrilham `0..index_count` sem sobreposição, e os índices de cada parte são
  validados contra os **seus próprios** vértices — as duas regras que impedem um desenho
  de ler os triângulos do material vizinho. `merge_parts` é uma função livre exactamente
  para serem testáveis sem GPU: uma regra só testada em máquina com ecrã é uma regra que
  a consola continua a errar.
- Sem alteração de ABI: `MeshHandle` continua um `u64` opaco e nenhuma struct `#[repr(C)]`
  pública mudou de tamanho.

6 testes novos em `mesh::gpu_mesh`, sem contexto GL.


### Publicado no crates.io — `giochi-engine` e `giochi-engine-3d` 0.5.6

```
giochi-engine        max_version=0.5.6   HTTP 200
giochi-engine-3d     max_version=0.5.6   HTTP 200
```

Verificado com um consumidor externo a compilar **do registry** (sem `path`, sem `git`):

```toml
giochi-engine-3d = { version = "0.5.6", default-features = false, features = ["sdl2-system"] }
```

```text
$ cargo run
giochi-engine-3d 0.5.6 from crates.io; cube = 24 vertices, 36 indices
```

Isto fecha a opção A da issue #23, que estava deliberadamente não oferecida. A opção B
(tarball + `SHA256SUMS`, agora em `v0.5.6`) continua a ser a recomendada: fixa os bytes
sem reservar um nome público.

Duas notas medidas no caminho:

- o primeiro upload falhou com `[28] Timeout was reached` — rede, não o crate; o registry
  confirmou que nada tinha entrado (`does not exist`) e a repetição passou;
- o upload de `giochi-engine` chegou primeiro à 0.5.6 que o `giochi-engine-3d`, o que
  valida a espera por camada no `publish.sh`: sem ela, o segundo crate teria falhado a
  resolver o primeiro.

`docs.rs` ainda não servia as páginas no momento da publicação (404 enquanto compila).


Nada por enquanto. O conteúdo anterior deste bloco foi liberado em 0.5.6.

## [0.5.6] — 2026-12-13

A primeira versão preparada para o crates.io, e a que inclui a correção da issue #26. A ABI C continua **7** e nenhuma assinatura pública mudou; `giochi_engine_version()` passa a responder `0x0005_0006`.

A 0.5.5 foi uma release de binários; esta sobe o número porque o conteúdo do crate tem de bater com a tag — publicar 0.5.5 a partir de um commit diferente do `v0.5.5` seria a divergência tag↔árvore que o `check-version.sh --tag` existe para impedir.

### Corrigido — o aviso de rotação do painel mandava procurar um defeito que não existia

`Platform::new` avisava sempre que um painel declarava rotação em `fbcon` e o driver era
KMSDRM. Desde a imagem de 2026-12-05 o `libSDL2` do `GIOCHI-SYSTEM` lê a propriedade DRM
`panel orientation` e apresenta o quadro já girado (`0001-kmsdrm-rotacao-do-painel.patch`,
`b4f2244`), portanto a engine desenhar direita é o comportamento correto — e o aviso era
falso (issue #26, medido no x55 com a imagem `1263fc6`).

O facto que distingue as duas imagens é o **modo entregue**, não o ângulo: paisagem
significa que o toolkit girou, retrato significa que ninguém girou.
`RotationReport::decide` (em `platform::rotation`) faz essa decisão a partir dos dois dados,
e `Platform::new` passa a:

- `info` quando o toolkit girou, nomeando o modo entregue (`1280x720`);
- `warn` apenas quando o modo entregue continua retrato;
- `info` quando o modo não pode ser lido, sem afirmar nenhum dos dois — um aviso que manda
  alguém à procura de um defeito tem de vir de uma medição.

Os comentários do módulo `rotation.rs` e a §9 de `docs/KMSDRM.md` diziam que aplicar a
rotação era trabalho de quem apresenta; passaram a dizer que é o SDL2 que a faz nas imagens
com o patch, e que o módulo serve para diagnóstico (e é o que distingue as duas imagens).


### Corrigido — três MSRV declarados eram falsos, e o PR vermelho do `egui`

O PR #25 do dependabot (`egui` 0.33.3 → 0.38.0) ficou vermelho, e a causa não é ruído:
`egui` 0.38 declara **Rust 1.95** contra o piso de 1.88 do workspace, e remove
`Context::run`/`Context::style`, move `TopBottomPanel` e torna `ColorImage::pixels`
privado — 33 erros de compilação. O `Cargo.toml` já documentava essa decisão e citava o
PR #9 (0.37.0), fechado pelo mesmo motivo; o que faltava era impedir a repetição.

Ao acrescentar o gate que faltava, ele reprovou o próprio `main` em três crates:

```text
giochi-editor      @ 1.88 -> notify@9.0.0 requires rustc 1.91
giochi-engine-capi @ 1.86 -> nalgebra@0.35.0 requires rustc 1.89, ordered-float@5.5.1 requires 1.90
giochi-racer       @ 1.88 -> a mesma cadeia de física
```

As promessas eram falsas há tempo, e nada as verificava: todos os runners usam `stable`
(1.100), portanto um bump que elevasse o piso real passava verde em todos os jobs e
publicava crates cuja `rust-version` era mentira. Medido: `cargo metadata` e `cargo tree`
devolvem 0 na árvore que viola; só um build apanha.

- `notify` voltou a `=8.2.1` (declara 1.85; 8.2.2 declara 1.88 e 9.0.0 declara 1.91, que
  foi o que o bump do dependabot introduziu), com `notify-types` fixado em 2.1.0. Assim
  `hot_reload` volta a caber nos 1.86 do `giochi-engine`.
- `giochi-engine-capi` e `giochi-racer` passam a declarar **1.90**, medido: `rapier` 0.36
  *declara* 1.86 mas resolve `nalgebra` 0.35 (1.89) e `ordered-float` 5.5.1 (1.90).
  `giochi-engine` e `giochi-engine-3d` mantêm 1.86 porque a física não está nas features
  por omissão.
- `scripts/check-msrv.sh` deriva o piso de cada crate do manifesto e compila com esse
  toolchain; verifica também `devtools`/`hud` a 1.88 e `hot_reload` a 1.86. Cada toolchain
  tem o seu `CARGO_TARGET_DIR` — partilhar um encheu o disco a 100 % durante a primeira
  execução, e o build falhava com ENOSPC em vez da mensagem de MSRV.
- `.github/workflows/msrv.yml` corre o gate quando um manifesto ou o `Cargo.lock` muda.
- `.github/dependabot.yml` ignora `egui` minor/major, com a tabela medida e a condição de
  revisão.

ADR-046 foi emendado com a tabela corrigida e a medição.


### Adicionado — gate de MSRV, e o PR vermelho do `egui`

O PR #25 do dependabot (`egui` 0.33.3 → 0.38.0) ficou vermelho, e o motivo não é ruído:
`egui` 0.38 declara **Rust 1.95**, enquanto o workspace declara 1.88 e quatro crates
declaram 1.86. Além disso remove `Context::run` e `Context::style`, move
`TopBottomPanel` e torna `ColorImage::pixels` privado — 33 erros de compilação.

O `Cargo.toml` já documentava essa decisão e citava o PR #9 (0.37.0), fechado pelo mesmo
motivo. O que faltava era impedir a repetição e, principalmente, **detetar a classe**:
nenhum gate verificava o MSRV, e todos os runners usam `stable` (1.100), portanto um PR
que elevasse o piso real passaria verde em tudo e publicaria uma crate cuja
`rust-version` era mentira. Medido: `cargo metadata` e `cargo tree` devolvem 0 na árvore
que viola; só um build apanha.

- `scripts/check-msrv.sh` deriva o piso de cada crate do próprio manifesto (próprio ou
  herdado) e compila com esse toolchain. Verifica também os conjuntos de features que o
  manifesto promete ficar no piso do workspace e não além (`devtools`, `hud`). Medido:
  falha em `giochi-engine @ 1.86` com `egui@0.38.0 requires rustc 1.95`, e passa na
  árvore atual.
- `.github/workflows/msrv.yml` corre o gate quando um manifesto ou o `Cargo.lock` muda —
  o único momento em que um piso pode regredir.
- `.github/dependabot.yml` passou a ignorar `egui` minor/major, com a tabela medida e a
  condição para revisitar (quando o piso puder ir a 1.95).

## [0.5.5] — 2026-12-13

Release de distribuição, não de API: a ABI C continua **7** e nenhuma assinatura pública mudou. `giochi_engine_version()` passa a responder `0x0005_0005`.

A 0.5.4 foi publicada como release de binários; esta é a primeira versão preparada para o crates.io, e o número sobe porque o conteúdo do crate tem de bater com a tag — publicar 0.5.4 a partir de um commit diferente do `v0.5.4` seria exatamente a divergência tag↔árvore que o `check-version.sh --tag` existe para impedir.

### Corrigido — o `403` do crates.io era um falso sinal, e o metadado apontava para o repo errado

A issue #23 citava `curl https://crates.io/api/v1/crates/giochi-engine-3d` → `403` como
prova de que a crate não é publicada. A conclusão estava certa, a prova não: o crates.io
responde **403 a qualquer pedido sem `User-Agent`**, para todas as crates. Medido em
2026-12-13, sem `User-Agent` tanto `giochi-engine-3d` quanto `serde` respondem `403`; com
um, respondem `404` e `200`. O `serde` é o controle que separa "não existe" de "o pedido
foi recusado".

`scripts/check-registry.sh` codifica isso: consulta `serde` primeiro e **recusa-se** a
reportar qualquer coisa sobre este workspace se o controle não responder `200` — um
endpoint bloqueado nunca pode ser lido como "não publicado". Estado atual medido: as cinco
crates respondem `404`, e isso é deliberado (as releases levam o tarball de código-fonte
com `SHA256SUMS`).

O metadado de publicação tinha um defeito real: `repository` apontava para
`xtrempkch-droid/GIOCHI-SYSTEM`, que não contém este código. Uma crate publicada assim
mandaria todos os links do crates.io e do docs.rs para o projeto errado. Corrigido para
`xtrempkch-droid/GIOCHI-ENGINE-3D`. `cargo publish --dry-run -p giochi-engine` passa
(2026-12-13), portanto publicar é um passo de release com token, não uma mudança de código.

### Corrigido — dependências yanked no `Cargo.lock`

O `cargo publish` avisou que cinco entradas do lockfile estavam **yanked** no registry:
`serde`/`serde_core`/`serde_derive` 1.0.229 e `pin-project-lite` 0.2.17 (além de
`owned_ttf_parser` 0.25.1). Lockfile com versão yanked continua a compilar, mas fixa
código que o próprio registry retirou.

`serde` e `pin-project-lite` subiram para 1.0.230 e 0.2.19: `cargo build --workspace
--all-targets` sem avisos de yanked, 75 suites verdes, clippy `-D warnings` limpo.

`owned_ttf_parser` **não** sobe: 0.25.3 quebra o `ab_glyph` que está no grafo —

```text
error[E0616]: field `face` of struct `PreParsedSubtables` is private
```

— porque o `ab_glyph` depende de um campo que deixou de ser público. O 0.25.1 fica até o
`ab_glyph` publicar uma versão compatível; é a única entrada yanked que resta no lockfile.

### Corrigido — o gate de performance comparava a árvore consigo mesma

O job `benchmarks` faz um segundo checkout para o baseline com `origin/main`. Num push
para `main` o checkout já tem o ref empurrado, portanto `origin/main` **é** o commit que
está a ser medido:

```text
Preparing worktree (detached HEAD 85631b3)
```

O gate reportou então três "regressões" de +10,0 a +10,3 % em
`engine_overhead/{present_only,step}/empty` — o mesmo código, no mesmo runner, duas vezes
(run `49102999627`, 2026-12-13). É a variância entre execuções, e é maior que o limiar de
10 %: uma moldura vazia custa ~141 us, dominada pelo caminho de `present` por software,
que depende do estado da CPU do runner e não do motor.

O baseline passou a ser `github.event.before` — o SHA que o ramo apontava antes do push —
com o pai como recurso quando resolve para o próprio commit (um `workflow_dispatch` na
`main`). Ver `docs/PERF_LOG.md` §"The CI gate compared the tree against itself".

### Corrigido — o gate de performance media a resolução do relógio

O baseline já estava correto (commit anterior), e o run `49105996019` falhou por outro
motivo: `engine_overhead/frame_stats/read` de **10,1 ns para 29,5 ns** — "+191,8% de
regressão" num commit que só mudou metadados de manifesto. Ler um relógio
`CLOCK_MONOTONIC` custa dezenas de nanossegundos, portanto 10 ns e 29 ns são um tique e
dois; o benchmark mede o harness, não o motor. O próprio `frame_stats()` copia um punhado
de inteiros.

`scripts/perf-compare.py` ganhou `--noise-floor` (padrão **100 ns**): benchmarks cujo
baseline está abaixo disso são impressos com `~` e **não** bloqueiam. Continuam visíveis —
um benchmark que desaparecesse do relatório seria pior — e o resumo diz quantos ficaram
sem nota, para que um monte crescente deles seja sinal de que o benchmark precisa de mais
trabalho por iteração, não de um limiar menor.

Verificado com dados sintéticos: 10,1 → 29,5 ns passa; 554 µs → 900 µs falha; e
`--noise-floor 0` restaura o comportamento anterior byte a byte.

### Adicionado — prontidão para publicar, e o que exige o dono

`scripts/publish.sh` publica o workspace **na única ordem que funciona** e separa o que é
verificável daqui do que exige credencial:

- `--check` (sem token): corre o dry-run de cada crate e classifica a falha. Medido em
  2026-12-13: `giochi-engine` e `giochi-net` passam; `giochi-engine-3d`,
  `giochi-engine-capi` e `giochi-engine-lua` ficam **bloqueados** com
  "no matching package named `giochi-engine` found" — porque o `cargo publish` resolve
  dependências do registry, nunca do workspace.
- `--publish` (após `cargo login`): recusa árvore suja, recusa um HEAD que a tag
  `v<versão>` não aponta, recusa uma versão já publicada, e espera cada camada aparecer
  no índice antes da seguinte.

`readme` passou a ser herdado da raiz do workspace — sem isso as páginas do crates.io e
do docs.rs ficariam em branco, porque o README não é procurado implicitamente no
directório pai. `giochi-engine` e `giochi-engine-3d` declaram
`[package.metadata.docs.rs] features = ["sdl2-bundled"]`, a única combinação SDL2 que
consegue construir no docs.rs.

O mínimo para o launcher é **dois** crates (`giochi-engine` e `giochi-engine-3d`), que é
o que `--minimal` seleciona; o conjunto é fechado porque `giochi-engine-3d` tem exatamente
uma dependência de path. Os outros três são independentes e podem ser publicados depois na
mesma versão, ou nunca. Sem token o `--publish` para com a explicação e **não publica
nada**. Publicar continua a ser uma decisão de distribuição irreversível, não uma mudança
de código.

## [0.5.4] — 2026-12-03

Correção de release: a `v0.5.3` publicada estava correta, mas duas coisas impediam a
próxima tag de passar. Nenhuma assinatura da C ABI v7 mudou; a ABI continua 7 e
`giochi_engine_version()` passa a responder `0x0005_0004`.

### Corrigido — `install-arm64-deps.sh` escrevia progresso no stdout

O contrato do script passou a ser: **uma linha no stdout, o caminho do sysroot**; tudo o
mais vai para o stderr. A versão anterior pedia `tail -1` aos chamadores, e o
`apt-get download` escreve `Fetched 42.4 kB in 1s (74.6 kB/s)` no stdout — o job de
release capturou essa linha como `CROSS_SYSROOT` e morreu antes de compilar:

```text
error: CROSS_SYSROOT=Fetched 42.4 kB in 1s (74.6 kB/s) does not exist
```

(run `47123633213`, 2026-12-03). O script agora guarda o stdout do chamador em `fd 3` e
aponta o stdout para o stderr, de modo que nem o `apt-get install` do amd64 (488 linhas
medidas) nem uma chamada futura podem entrar na resposta. Os dois workflows validam o
valor capturado com `[[ -d "$sysroot" ]]`, para que um protocolo quebrado falhe com uma
mensagem clara em vez de no linker.

### Nota — `v0.5.3.1` não é uma tag válida

`scripts/check-version.sh --tag` compara a tag com a versão do workspace, que tem três
componentes. Uma tag `v0.5.3.1` é recusada por desenho; este release é o `v0.5.4`.

## [0.5.3] — 2026-12-03

O que estava em `[Unreleased]` é 0.5.3. Aditivo: nenhuma assinatura da C ABI v7 mudou, e as
adições de ABI são funções novas (`giochi_renderer3d_set_fog`,
`giochi_renderer3d_set_frustum_culling`, `giochi_renderer3d_set_bloom`), nada removido nem
reordenado.

### Corrigido — o CI de cross-compile instalava arm64 no runner e falhava

`scripts/install-arm64-deps.sh` fazia `apt-get install libsdl2-*:arm64`. Isso regista
pacotes arm64 no dpkg do runner, e falha de duas formas medidas: `E: Unable to correct
problems, you have held broken packages` (job `47069509690`) e, numa imagem limpa,
`/usr/bin/python3.12: Exec format error` — um `postinst` arm64 a correr num core x86_64.
A closure arm64 dos `-dev` é insatisfazível por desenho (`libglib2.0-dev:arm64` depende de
`libglib2.0-dev-bin:arm64`, que a Ubuntu publica só para o host).

O script passou a **extrair** em vez de instalar: resolve a closure de runtime com
`apt-get install --print-uris`, descarrega os `.deb` arm64 (runtime + os quatro `-dev`) e
extrai tudo com `dpkg -x` para um sysroot. Nenhum pacote arm64 entra no dpkg do host, e
nenhum `postinst` corre. `scripts/build-aarch64.sh` passou a emitir
`-Wl,-rpath-link` para cada directoria do sysroot com `.so`: `-L` encontra a biblioteca
nomeada na linha de comando, mas o `ld` resolve os `DT_NEEDED` dela por `-rpath-link`, e
sem isso o link morria em `undefined reference to png_read_image@PNG16_0`.

O mesmo sysroot serve o smoke de QEMU: o script inclui `libegl1`, `libgles2`,
`libegl-mesa0`, `libgl1-mesa-dri` e `libgbm1`, e recria o layout merged-`/usr`
(`/lib -> usr/lib`) que vem dos `postinst` e não de nenhum `.deb`. O job `link` passa a
exportar `CROSS_SYSROOT` a partir da última linha do script, e `qemu-smoke.sh` usa-o como
raiz do QEMU quando `QEMU_SYSROOT` não está definido. Validado num `ubuntu:24.04` limpo:
113 pacotes extraídos, `--workspace --all-targets` ligado, e o smoke dos três binários
passou.

### Corrigido — o primeiro `v0.5.3` publicado foi construído a partir de `28508bd`

O release `v0.5.3` (run `47069127685`) correu a partir de `28508bd`, o commit do bump de
dependências, cuja árvore ainda dizia `0.5.1`: o `include/giochi.h` do arquivo publicado
documenta `0.5.1` e o tarball não traz `docs/regras.md` nem a secção `[0.5.3]` deste
changelog. A tag apontava para `7bd65ae`, não para o que foi construído. O release foi
refeito a partir da tag, com a verificação `check-version.sh --tag` como passo bloqueante
antes de qualquer build; os assets publicados passam a ser 0.5.3 e incluem
`giochi-engine-*-source.tar.gz` + `SHA256SUMS` (issue #23).

Uma tag de quatro componentes (`v0.5.3.1`) é rejeitada pela mesma verificação: a versão do
workspace é `0.5.3`, e o gate compara as duas.

### Corrigido — a versão do workspace não batia com a tag `v0.5.2`

Medido: `git show v0.5.2:Cargo.toml` declara `version = "0.5.1"`, e não havia seção
`[0.5.2]` no changelog. O release `v0.5.2` foi publicado com assets cujo
`giochi_engine_version()` responde `0x0005_0001`. `scripts/check-version.sh` não pegava
porque ele compara os arquivos **entre si**, não com a tag. Duas ações:

- a árvore passou a **0.5.3**, que é o próximo release; `v0.5.2` não é reaproveitada porque
  a tag já aponta para um commit que não contém este trabalho;
- `scripts/check-version.sh` ganhou um modo `--tag vX.Y.Z` (e o CI o chama com a tag do
  evento) que falha quando a versão do workspace não é a da tag.

Quem consome `v0.5.2` deve tratar `giochi_engine_version()` como 0.5.1, ou esperar a 0.5.3.

O Salto B: o **editor visual** (fases 30–40) e a **Production Pack** de que as fases 41–45
dependem. Aditivo por construção — nenhuma assinatura das fases 1–29 mudou, e é por isso que
a ABI C avança só de 6 para 7.

### Adicionado — `giochi-editor`, o editor visual (fases 30–40)

- Crate novo, binário + biblioteca: menus, quatro painéis (hierarquia, inspector, viewport,
  asset browser), câmara orbital, viewport desenhado como wireframe projetado, gizmos de
  translação/rotação/escala, AABB tracejada, criar/apagar/duplicar/reparentar nós.
- **Undo/redo por comandos** (ADR-069): cada gesto contínuo — arrastar um gizmo, mexer num
  slider — entra na pilha como **um** passo, não sessenta.
- Sessão: lista de recentes, autosave num `.autosave` separado, recuperação ao abrir e
  pergunta ao sair com alterações por gravar (ADR-070).
- **Play preview** numa segunda janela OpenGL, com a conversão cena→renderer a ser dados puros
  (`PlayPlan`), para o jogo das fases 41–45 a poder reutilizar (ADR-071).
- **Pacote standalone** (`scripts/package-editor.sh`): pasta com binário, ícones, README,
  `VERSION` e `MANIFEST.txt`, com os assets procurados ao lado do binário (ADR-072).
- Estrutural: o backend egui do motor passou a ser API de host pública
  (`giochi_engine::ui::{EguiBackend, translate_event}`, ADR-062) e o `RenderContext` ganhou
  `set_resizable` e `read_pixels_rgba`.

### Adicionado — Production Pack (pré-requisito das fases 41+)

- **glTF/GLB** (`giochi_engine_3d::mesh::load_gltf`, ADR-073): `.gltf` e `.glb`, buffers em
  chunk GLB, `data:` URI e ficheiro ao lado; transformações dos nós assadas nos vértices;
  um material por primitiva. O crate `gltf` entra **sem** a feature `import` (traz o `image`,
  cujo MSRV é 1.88) e o `base64` vem com ele.
- **Materiais PBR-lite** (ADR-074): `Material` com `emissive`, `metallic` e `roughness`, e
  `shininess`/`roughness` a coexistirem com um factor de conversão documentado.
- **Câmaras de jogo** (`giochi_engine_3d::camera`, ADR-076): perseguição com atraso
  exponencial, shake determinístico e cutscenes com keyframes e easing.
- **Pathfinding A\*** (`giochi_engine::nav`, ADR-075): grelha com recusa de corte de esquina,
  desempate total e `smooth`.
- **Slots de save** (`giochi_engine::save`, ADR-077): cabeçalho do motor + payload opaco,
  gravação atómica, 8 slots por número.
- **Buses de áudio** (`giochi_engine::audio::Bus`, ADR-079): master/SFX/música/UI como
  multiplicador do master, aplicado ao canal já aberto.
- **i18n** (`giochi_engine::i18n`, ADR-078): catálogos `key = value`, substituição de uma só
  passagem, cadeia de fallback e deteção de placeholders divergentes entre línguas.

### Adicionado — `giochi-racer`, o jogo (Salto C, fase 41)

- Crate novo, binário + biblioteca: uma pista lida de um `.scene` do editor, um carro
  arcade com corpo Rapier de rotações travadas, câmara de perseguição, contagem de voltas
  por portões em ordem e HUD por `GlesHud`.
### Adicionado — `giochi-racer`, fase 43: adversários, grelha e classificação

- **Linha de corrida em cada pista**: nós `Waypoint N` no `.scene`, com a velocidade pedida
  em `scale.x` (km/h) — a mesma convenção do raio dos portões. 6 / 9 / 16 nós: um por curva e
  um no meio de cada reta longa. `giochi-racer/scripts/generate-waypoints.py` calcula as
  velocidades a partir do `CarConfig` (31 km/h nas curvas, 100 km/h nas retas) e o seu
  `--check` corre em `scripts/gates.sh`, para uma cena editada à mão não divergir do gerador.
- **`giochi-racer/src/ai/`**: `Route` (geometria pura — ponto de mira, volta fechada,
  travagem planeada para as curvas em 80 m), `Pilot` (o controlador sem carro) e `AiDriver`
  (um `Car` com um `Pilot` dentro). Os adversários conduzem o mesmo corpo, os mesmos
  colisores e o mesmo modelo que o jogador; só a fonte de input difere.
- **`giochi-racer/src/race/`**: `Field`, a corrida inteira **sem GL** — mundo, jogador,
  adversários, voltas, resgates e classificação — e `starting_grid`/`classify`. O `RaceGame`
  ficou a camada de desenho, o que torna a simulação testável sem contexto gráfico.
- **Grelha de quatro lugares**: o jogador na *pole* e três adversários atrás, dois a dois.
  Ritmo de 100 %, 93 % e 86 % e faixa própria (−1,6 m / 0 m / +1,6 m): sem a faixa o mais
  rápido bate na traseira do mais lento e a corrida passa a ser uma fila.
- **HUD**: lugar (`P2/4`) e distância ao carro da frente, e o ecrã de resultados passa a
  dizer em que lugar se acabou. A distância é em metros e não em tempo, porque o jogo não
  guarda um histórico de tempos por portão que lhe permita saber um tempo.
- **Testes**: `tests/waypoints.rs` (a linha é um ciclo, todos os portões estão nela, e três
  voltas em cada pista às velocidades do ficheiro) e `tests/race_field.rs` (quatro carros na
  grelha de cada pista, todos acabam, a ordem por ritmo verifica-se, um circuito sem linha
  continua a ser um contra-relógio, e o *restart* devolve o campo à grelha).

### Corrigido — um passo de física por frame, não um por carro

`Car::step` avança o mundo Rapier. Com quatro carros, uma corrida chamava-o quatro vezes por
frame e o mundo corria à quádrupla velocidade: os carros saíam da grelha, atravessavam as
barreiras e ficavam na relva em cinco segundos, com a velocidade reportada a ser um quarto da
distância percorrida. `Car::apply` passou a **propor** (modelo + corpo) e o `Field` faz
`world.step` uma só vez, depois de todos proporem; `Car::step` mantém-se para um carro. O bug
foi encontrado por um teste de quatro carros, não por inspeção.

### Adicionado — `giochi-racer`, fase 42: três pistas, voltas e resultados

- **`assets/tracks/track_medium.scene`** (figura-8, ≈414 m, 6 checkpoints) e
  **`track_hard.scene`** (serpentina de 4 retas com uma lomba de 1 m, ≈640 m, 8
  checkpoints), ambos no formato de cena do editor. Gerados por
  `giochi-racer/scripts/generate-tracks.py`, que fica no repositório para a geometria ser
  revisível como aritmética; o editor abre-os e grava-os como qualquer outra cena.
- **`tests/lap_logic.rs`**: um piloto *pure-pursuit* conduz o **carro físico** por uma volta
  completa nas três pistas (19 s / 33 s / 76 s), e um teste corta a pista de propósito para
  provar que a volta é invalidada. É o protótipo do seguidor de waypoints da Fase 43.
- **Ecrã de resultados**: total, melhor volta, `NEW BEST` contra o record da sessão e as
  teclas que funcionam ali (`R` recomeça, Start/Esc sai). Medido por pixels em
  `tests/results_overlay.rs`, porque um painel que não desenha é indistinguível de um que
  funciona.
- Recorde por pista em memória (`HashMap` no `main`), como o plano pede para a 42.
- `docs/TRACK_SPECS.md` com as três pistas, as tabelas de medidas e a razão de cada escolha
  de geometria (paredes que param antes do cruzamento, diagonais sem paredes).

- **A pista é dados** (`assets/tracks/track_easy.scene`, oval de 200 m): a convenção de
  nomes (`Start`, `Checkpoint 1`…) está em `giochi-racer/docs/TRACK_SPECS.md` e é medida
  por `tests/track_specs.rs` a cada `cargo test`.
- O carro é gerado (caixa, cabine e quatro cilindros), sem asset externo, e o seu modelo de
  condução não precisa de GL nem de Rapier — é testado à parte, e a pista é conduzida de
  verdade em `tests/physics_track.rs`.
- `scripts/check-version.sh` e `scripts/check-features.sh` passaram a cobrir o crate novo;
  `ci.yml` corre o jogo headless, verifica a captura e os testes por frame.
- **Corrido no hardware real em dois SoCs** com o mesmo binário: R35S (Mali-G31, 640×480) e
  x55 (Mali-G52, 720×1280 retrato), ambos a ~59,5 fps por KMSDRM, 5,9 ms e 4,7 ms de CPU por
  frame, gamepad detetado nos dois, ecrã restaurado por
  `giochi-racer/scripts/device-run.sh`. No x55 o HUD cai nos cantos de um ecrã retrato sem
  uma linha de código por aparelho.
- Aberto em `docs/KMSDRM.md` §9: o painel do x55 é retrato e a consola roda-o
  (`fbcon=rotate:3`), mas o motor não tem passo de rotação, por isso um jogo por KMSDRM
  nesse aparelho aparece a 90°. É do `giochi_engine::platform`, não do jogo. Achado de build documentado em
  `docs/CROSS_COMPILE.md`: um binário do `build-aarch64.sh` exige a glibc *do host* e não
  arranca num console mais antigo; a construção passou a ser feita num contentor com a glibc
  do alvo.

### Corrigido — Stability Pack, fase S2 (a física perdia um passo conforme o framerate)

- **`ACCUMULATOR_EPSILON`** (`giochi-engine-3d/src/physics/mod.rs`): o acumulador compara
  com `timestep × (1 − 1e-4)` em vez de exigir um passo inteiro. `1/144` não é
  representável em f32 — 144 deles somam `0.99999994` — por isso um segundo a 144 fps
  integrava 599 passos em vez de 600. Em repouso a diferença era zero; a meio da queda,
  **0,164 m**. Depois da correção, 30/60/120/144/240 fps correm 600 passos em 10 s e 60 em
  1 s, com desvio **0,0** a 1 s e a 10 s, em debug e release.
- O resíduo sobrante é limitado com `.max(0.0)`, para a tolerância não deixar dívida
  negativa; e um teste fixa o limite no outro sentido
  (`the_tolerance_never_adds_a_step_when_the_time_is_genuinely_short`).
- **Nenhuma mudança de layout** de struct, portanto a C ABI não se move (R6).
- `tests/physics_determinism.rs` e `tests/transform_sync.rs` passam a correr na suite (9
  testes deixam de estar `#[ignore]`), e o Racer mantém a assinatura de frame: 10,000 s de
  corrida e as mesmas 196 cores na captura.
- Deliberadamente **não** feito nesta fase, com o motivo em `docs/STABILITY_DECISIONS.md`:
  extrair um `FixedTimestep` separado (duplicaria estado existente) e interpolar a posição
  dos corpos no render (é uma feature, nenhum critério da DOD a mede; a condição de
  revisita ficou em `IDEAS_STABILITY.md`).

### Adicionado — Stability Pack, fase S1 (régua + infraestrutura de teste)

- `docs/STABILITY_DOD.md`: **20 critérios objetivos** de "estável", cada um com o comando
  que o mede, o limiar e o estado no dia. Três critérios subjetivos foram reformulados até
  serem mensuráveis (jitter de câmara → deslocamento por frame; "sem panic em lib" → sem
  panic nos caminhos de reload e teardown; VRAM → bytes estimados pelos registos).
- `docs/STABILITY_METRICS.md` com o **baseline medido**: `mini_fps` 4 draw calls a 1.00 e a
  0.75, `ball_balance` p99 0,09 ms e 0/300 frames acima de 20 ms, `physics_3d_demo` 24
  corpos com o jogador bloqueado pela parede e apoiado no chão.
- `docs/STABILITY_DECISIONS.md` com o porquê de cada limiar e o que foi recusado, e
  `IDEAS_STABILITY.md` com o que fica fora do escopo.
- **Sete ficheiros de teste novos** (26 testes) em `giochi-engine-3d/tests/`, todos
  `#[ignore]` com a fase que os ativa: `physics_determinism`, `transform_sync`,
  `material_contract`, `mesh_collider`, `scene_load_unload_loop`, `hot_reload_safety`,
  `renderer_state`. Onde a propriedade já era verdadeira, o teste tem a asserção real e não
  um `todo!()` — por isso a S1 provou quatro critérios em vez de os adiar todos.
- `.github/workflows/stability.yml`: corre as propriedades em **release** (onde o código de
  float e o solver do Rapier diferem do debug) e reporta a DOD por passo nomeado, além dos
  comandos de regressão do R7 (Play do editor, Racer na pista, três demos).
- **Bug encontrado pela régua**: o acumulador da física perde um passo de integração
  conforme o framerate divide o tempo — `144 × 1/144 = 0.99999994` em f32, 599 passos em
  vez de 600. Em repouso a diferença é zero; a meio da queda é **0,164 m** depois de 1 s.
  Fica como teste de aceitação da S2, a falhar de propósito.
- Nenhuma alteração de código de produção nesta fase.

### Adicionado — leitura da rotação do painel (`giochi_engine::platform::rotation`)

- `panel_rotation()` lê `/sys/class/graphics/fbcon/rotate` (o mesmo ficheiro que o launcher
  do GIOCHI-OS lê) e devolve `PanelRotation`, a rotação que a aplicação tem de aplicar para a
  imagem ficar direita. O mapeamento é o medido no x55 (`3` → quarto de volta
  anti-horário), não um nome de aparelho; `apply_to_size` troca largura e altura nos quartos
  de volta, que é o que torna um painel 720×1280 utilizável como ecrã de 1280×720.
- `Platform::new` regista-a uma vez quando o driver é KMSDRM, para que um jogo de lado tenha
  diagnóstico. O passo de apresentação (rodar o alvo e fazer o blit, ou a propriedade
  `rotation` do plano primário) continua aberto para a Fase 45/46, como `docs/KMSDRM.md` §9
  descreve.

### Corrigido — o editor não conseguia ser compilado para o console

- `giochi-editor` não tinha secção `[features]`, por isso `--features sdl2-system` era um
  erro em vez de um encaminhamento, e o pacote ARM64 da Fase 46 não podia existir. Passa a
  ter `default = ["sdl2-bundled"]` e `sdl2-system`, com `default-features = false` nas
  dependências de `giochi-engine`/`giochi-engine-3d`, que é o que impede o `bundled` de
  voltar pela união de features. `scripts/check-features.sh` cobre agora os sete crates em
  vez de seis, e portanto teria falhado antes desta correção.

### Corrigido — `build-aarch64.sh` podia produzir um binário que não arranca no aparelho

- O linker regista as versões de símbolos da libc **do host**: medido a 2026-11-18, um
  binário construído no Ubuntu com glibc 2.43 exige `GLIBC_2.43` e morre no R35S com 2.41.
  `scripts/build-aarch64.sh` ganhou `--container`, que corre o mesmo script em
  `debian:13-slim` (glibc 2.41) com o repositório montado só de leitura e o `target/`
  gravável. O contentor é **autónomo**: instala o `gcc`/`g++` de cross e as bibliotecas
  SDL2 `image`/`mixer`/`ttf` de ARM64 por multiarch do dpkg, por isso corre numa máquina que
  nunca viu a consola. Medido: o mesmo código que no host exige `GLIBC_2.43` passa a exigir
  **`GLIBC_2.35`**, e o R35S tem 2.41.
- Todos os builds passam a imprimir o **piso de glibc** de cada binário produzido
  (`readelf -sW --dyn-syms`) e a falhar quando `GIOCHI_TARGET_GLIBC` diz que o aparelho é mais
  antigo. O `device-run.sh` já recusava a implantação pelo `ldd --version` do aparelho.
- O mesmo script deixou de exigir um binário `giochi-demo`: com `-p giochi-racer` não existe
  um, e o gate acusava uma falha que não era.

### Adicionado — ABI C v7

- `giochi_audio_set_bus_volume(int32_t bus, int32_t v)` e
  `giochi_audio_bus_volume(int32_t bus)`, na secção 5.6 do contrato. Aditivo: nenhuma
  declaração anterior mudou. Sobe para 7 porque um consumidor de v6 compilado contra este
  header não liga contra uma biblioteca v6 — "aceita a versão para que foste compilado" é a
  promessa inteira.
- O preâmbulo do header gerado vive em `giochi-engine-capi/cbindgen.toml`; editá-lo no `.h` é
  perdido na geração seguinte.

### Corrigido — o editor reportava uma versão que não existe

- `giochi-editor` declarava `version = "0.1.0"` em vez de herdar a do workspace, por isso
  `giochi-editor --version`, a janela, o About e a pasta do pacote diziam `0.1.0` enquanto o
  motor que ele embebe dizia `0.5.1`. Passa a `version.workspace = true`, com as dependências
  de caminho presas à versão do workspace como nos outros seis crates.
- `scripts/check-version.sh` não verificava o `giochi-editor` **nem** o `giochi-net`: a versão
  do editor podia divergir sem nada falhar. A lista passou a ser a dos membros do workspace, e
  `scripts/package-editor.sh` lê a versão herdada em vez de exigir um literal.

### Adicionado — issues #13 e #19 (pipeline 3D)

- **Frustum culling na CPU** com esfera envolvente calculada no upload, descarte por
  instância no `draw_instanced` e métricas `frame_culled_draws`/`frame_culled_instances`;
  `GIOCHI_FORCE_NO_CULLING=1` para A/B.
- **Fog** linear e exponencial-quadrada nos shaders padrão, com `set_fog` e sanitização.
- **Bloom** (bright pass + blur separável + composição que também faz o upscale).
- **OBJ multi-material**: `load_obj_primitives`/`load_obj_meshes` com `Kd` e `map_Kd`.
- **`GIOCHI_RENDER_SCALE`**: escala inicial do renderer, para um build sem teclado.

### Adicionado — issues #18 e #23

- `docs/regras.md` (regras adotadas), ADR-080 (condição de saída do ADR-034) e
  `docs/CONSUMING.md` (como outro repositório consome a engine).
- `scripts/package-engine-source.sh` + job `package-source`: release passa a anexar o
  workspace autônomo das duas crates com `SHA256SUMS`.
- `GIOCHI_STRICT_GPU`, `GIOCHI_AUDIO=silent`, exemplo `gpu_info` e o teste de consequência
  de imagens (`image_probe`), ligados ao `scripts/hardware-check.sh`.
- `scripts/qemu-smoke.sh` + etapa no `cross-compile.yml`.

### Medido no R35S (2026-12-02)

- `GL_RENDERER = Mali-G31 (Panfrost)`, `geometry_shader = false`,
  `MAX_VERTEX_UNIFORM_VECTORS = 4088`.
- `mini_fps` 600 frames: 59,9 fps, 3 draws/quadro, **23,2 MB** de pico de RSS,
  103 instâncias descartadas pelo frustum por quadro.
- `set_render_scale`: 5,78 ms → 4,63 ms (0,75) → 3,70 ms (0,50) de tempo de desenho.
- `giochi-racer` com fog: 59,2 fps. Tabelas e comandos em `docs/PERF_LOG.md`.

## [0.5.1] — 2026-11-15

### Corrigido — o snapshot descartava o sinal da posição e truncava `hp` (**protocolo v1 → v2**)

- **`x`/`z` do inimigo iam quantizados em centímetros `u16`, o que descartava o sinal**
  (`if cm <= 0.0 { return 0 }`). Num mundo centrado na origem — o caso de qualquer mapa de
  arena — metade das coordenadas colapsava em `x = 0` / `z = 0`: o cliente desenhava a
  horda toda sobre os eixos e, num jogo que empacota o rumo do carro nos 16 bits de `hp`,
  os carros remotos andavam de lado. O host, que simula, ficava certo — o defeito só
  existia no fio. Passam a viajar como `f32`, o mesmo tipo do campo, sem conversão nenhuma.
- **`hp` ia como `u8`** (só o byte baixo de um `u16`). Um valor de 16 bits chegava dividido
  por 256. Passa a viajar como `u16`.
- **`VERSAO_PROTOCOLO` 1 → 2**, obrigatoriamente: o layout mudou e um cliente v1 contra
  host v2 leria campos deslocados. O handshake recusa, que é o comportamento desejado.
- Custo: **14 bytes por inimigo em vez de 9**. O teto por datagrama cai de 132 para 85
  inimigos — acima disso o encoder trunca em silêncio, então a área de interesse passa a
  ser o que decide quem o cliente vê, não só quanta banda se gasta.
- **`Host::ultimos_envios` conta agora o que coube no datagrama**, não o que o filtro de
  AOI devolveu. Era uma métrica a mentir a favor do AOI: dizia 150 quando 85 saíam.

### Corrigido — testes que não cruzavam o tipo

`todas_as_variantes_fazem_ida_e_volta` usava só coordenadas positivas e `hp < 256`, ou
seja, testava a identidade e não o fio. Passa a incluir uma coordenada negativa e
`hp = 0xABCD`, e há testes novos para posição exacta bit a bit, `hp` de 16 bits e para
`TAM_INIMIGO` igual ao que o codificador escreve (a constante já estivera errada duas
vezes, e nas duas o sintoma apareceu em campo).

## [0.5.0] — 2026-11-14

O Growth Pack: reload, ferramentas, UI, partículas, animação e física — cada fase aditiva,
com os seus gates, guias e um exemplo executável. **C ABI v6.**



### Adicionado — HUD sobre 3D (pendência da Fase 21)

- **`giochi-engine-3d::ui::GlesHud`** (feature `hud`): um `egui::Context` pintado com GLES
  2.0, para o caminho 3D que não usa `sdl2::render`. Um par de shaders, um VBO, um IBO e um
  `glScissor` por desenho; `Mesh::split_to_u16` cobre a ausência de índices `u32` em GLES
  2.0 e os ponteiros de atributo são religados a cada chunk porque não há VAO. O pintor
  repõe todo o estado GL que muda, para o chamador poder continuar a desenhar.
- `mini_fps --hud` mostra fps, posição do olho e, com `--physics`, o número de corpos e se o
  jogador está apoiado. `tests/hud_render.rs` prova por pixels que o overlay pinta.
- O HUD é de leitura: não traduz input (ADR-059).

### Adicionado — ABI C v6: partículas, animação, consola e hot reload

- **Partes VI–IX da ABI C** (`GIOCHI_ABI_VERSION 6`, aditivas): `giochi_particles_*` com
  `GiochiParticleConfig` e um handle opaco por sistema; `giochi_animator_*` para faixas
  horizontais de spritesheet (`0` toca uma vez, `1` repete, `2` vai e volta);
  `giochi_console_*` com a saída copiada para um buffer do chamador; e
  `giochi_hot_reload_*`.
- A consola e o hot reload **existem em qualquer build**: sem `devtools`/`hot_reload`
  devolvem `GIOCHI_ERROR_UNSUPPORTED` e explicam como recompilar, porque o header é um
  contrato e não pode mudar com as features de quem compilou a biblioteca. Cada função
  gated é uma única definição com o `#[cfg]` no corpo — duas definições produzem duas
  declarações no header, e foi o que aconteceu na primeira tentativa.
- `giochi.h` regenerado e verificado; `c_smoke` e `python_smoke` cobrem as quatro partes
  com e sem as features, e derivam `GIOCHI_ABI_VERSION` do header em vez de repetirem o
  número.

### Corrigido — o controlador de personagem colidia consigo próprio

- `PhysicsWorld3D::move_character` não excluía a cápsula do próprio personagem da consulta
  do `move_shape`. Cada shape cast batia primeiro no personagem e o controlador devolvia
  uma translação projectada sobre a sua própria superfície, pelo que um walker derivava de
  lado, não atravessava uma porta e acabava por cair fora do mundo. A consulta passa a usar
  `QueryFilter::exclude_collider`; o teste de regressão pede dez frames de 0.05 unidades e
  exige 0.5 no total, sem deriva em z.

### Adicionado — física nos exemplos (pendências da Fase 24)

- `mini_fps --physics` (feature `physics-3d`): o walker passa a ser uma cápsula cinemática
  conduzida pelo controlador de personagem, com as caixas de obstáculo como colliders fixos
  e Space para saltar. O caminho por omissão não mudou, para os números das fases 12–17
  continuarem comparáveis.
- `examples/platformer_2d.rs` (feature `physics-2d`): gravidade, pulo condicionado a um
  raio de chão e plataformas sólidas em escada, com um modo `--auto` que sobe e alcança o
  alvo. `mini_game` é um shooter sem gravidade e ficou como estava.

### Adicionado — Fase 24: física e C ABI v5

- **Física 2D** (`giochi-engine::physics`, feature `physics-2d`): `PhysicsWorld2D` com
  passo fixo de 60 Hz e acumulador limitado a quatro subpassos, corpos `dynamic`/`fixed`/
  `kinematic`, colliders de caixa, círculo e cápsula, contactos `Started`/`Stopped` e
  `raycast` com normal. Handles `u64` nunca reutilizados: um handle morto devolve
  `InvalidBody` em vez de endereçar outro corpo.
- **Física 3D** (`giochi-engine-3d::physics`, feature `physics-3d`): o mesmo contrato com
  rotação por quaternião, mais um controlador de personagem sobre o
  `KinematicCharacterController` do Rapier — deslizar em paredes, subir degraus e reportar
  `grounded`.
- **C ABI v5**: `GIOCHI_ABI_VERSION` 5, nove funções `giochi_physics_*` e o tipo opaco
  `GiochiPhysicsWorld` (`docs/C_ABI_CONTRACT.md` §20). Aditiva: um consumidor da v1–v4
  compila e corre sem alterações. `giochi.h` regenerado e verificado em CI; testes C e
  Python criam um mundo, deixam uma caixa cair e leem a posição.
- `examples/physics_2d_demo.rs` e `examples/physics_3d_demo.rs`, `tests/physics_2d.rs`,
  `docs/PHYSICS.md` e ADR-057.

### Adicionado — Fase 23: animação

- **Animação de spritesheet** (`giochi_engine::animation::SpriteAnimation`): frames como
  recortes da textura, com duração individual, `from_strip` para faixas horizontais e
  `PlaybackMode::{Once, Loop, PingPong}` (o ping-pong não repete os endpoints). `update`
  aceita deltas grandes e reduz o trabalho ao ciclo, `pause`/`play`/`reset` controlam a
  reprodução e `draw` desenha pela câmara e pelo batch normal de sprites.
- **`Tween<T>` e `Easing`**: interpolação tipada (`f32`, `Vec2`, `Color`) com curvas
  linear/ease-in/ease-out/ease-in-out, reaproveitando o trait `CurveValue` das partículas em
  vez de duplicar a aritmética.
- **`AnimationStateMachine`**: transições declaradas por par `(estado, evento)`, com estados
  e eventos como IDs da aplicação; um evento sem transição é ignorado em vez de ser erro.
- `examples/animation_demo.rs`, `docs/ANIMATION.md`, ADR-056 e `tests/animation_render.rs`
  (prova por pixel que a região de origem escolhida chega ao framebuffer).
- `perf_regression` passa a exigir **0 alocações** por frame na actualização de 256 tweens
  mais uma animação de spritesheet.

### Adicionado — Fase 22: partículas

- **Partículas 2D** (`giochi_engine::particles`): curvas tipadas para tamanho, cor, velocidade
  e rotação; emissores (`ParticleEmitter` implementado por um emissor configurável e pelos
  presets) e um pool de CPU limitado com seed determinística, para que uma demo ou um teste
  produza sempre a mesma imagem.
- **Tint por vértice no batch 2D**: uma partícula colorida deixa de forçar uma chamada por
  sprite. A ordem de submissão é preservada e só o quad com `tint == WHITE` continua a usar o
  caminho rápido de uma cópia. `tests/particles_render.rs` confirma 1.000 partículas da mesma
  textura em **1 draw call** e valida os pixels tintados.
- **Partículas 3D** (`giochi-engine-3d::particles`): pool de billboards, ordenação
  trás-para-a-frente e desenho instanciado com o fallback já existente.
- Demos `particles_2d_demo`/`particles_3d_demo`, guia `docs/PARTICLES.md` e opção
  `--particles` no `mini_fps` (Space para emitir; emissão automática em `--auto`).

### Adicionado — Fase 21: sistema de UI

- **Widgets da engine** (`giochi_engine::ui`): `Button`, `Slider`, `Checkbox`, `TextInput`,
  `ComboBox`, `ProgressBar`, `Image`, mais `label`/`heading`/`muted` e os layouts
  `vertical`/`horizontal`/`group`. Nenhum tipo do `egui` aparece numa assinatura do engine
  (ADR-055), e cada widget sanear os próprios valores (`NaN`, intervalo invertido, tamanho
  não-positivo) em vez de deixar o jogo derrubar o frame.
- **Temas** `dark`, `light` e `retro` (verde fosforescente sobre preto, cantos retos,
  monoespaçada), aplicados por frame via `Engine::set_ui_theme`.
- **`Scene::wants_ui`/`Scene::render_ui`**: a cena desenha seu próprio menu; responder
  `false` faz o engine não rodar egui nenhum naquele frame.
- **Um passe egui para tudo**: consola (painel inferior) e cena (painel central) dividem o
  mesmo contexto e o mesmo atlas de fonte, então uma tecla consumida pela consola não chega
  à cena e a VRAM do painel conta a verdade.
- `examples/ui_demo.rs` (menu, opções com slider/checkbox/input/combo/barra, três temas) e
  `docs/UI.md`. `tests/ui_render.rs` prova por pixels que a UI desenha e que os três temas
  produzem imagens diferentes.

### Pendente nesta fase

- **UI sobre 3D.** Os exemplos 3D conduzem `RenderContext3D` diretamente, sem
  `Engine`/`Scene`; um HUD 3D precisa de um backend egui em GLES. Registrado em
  `PROGRESS.md` e em `IDEAS.md`, não entregue.


### Adicionado — Fase 20: debug tools

- **Consola in-game (`F2`, feature `devtools`)**: scrollback de 512 linhas, histórico de
  100 comandos, autocomplete com `Tab`, `Up`/`Down`, e dez comandos embutidos (`help`,
  `clear`, `fps`, `entities`, `time_scale`, `god`, `noclip`, `spawn`, `reload_shaders`,
  `dump_frame_stats`). Eventos consumidos pela consola não chegam ao `Input`, então
  escrever não move o jogador.
- **`DebugDraw` (`F3`)**: linhas, retângulos, grids 2D e `draw_aabb_3d`/`draw_ray_3d`/
  `draw_grid_3d` com matriz view-projection — projetados, sem passe `GL_LINES` (ADR-054).
  Buffer por frame, limpo em `render`.
- **Overlay expandido (`F1`)**: draw calls por categoria, VRAM estimada, entidades,
  comandos, `time_scale`, estado e contadores do hot reload.
- **Integração egui própria** (ADR-052): `egui` 0.32.3 (MSRV 1.85, abaixo do piso de 1.86)
  e um backend de ~400 linhas sobre `SDL_RenderGeometry` e o registry de texturas; sem
  `egui-sdl2`, sem segundo `glow`, sem subir o MSRV. `tests/devtools_render.rs` prova por
  pixels que a consola desenha e que fechada não desenha nada.
- `Engine::set_time_scale` / `time_scale` (0 pausa, teto 8) e
  `Engine::devtools()`/`devtools_mut()`.
- `examples/devtools_demo.rs` e `docs/DEVTOOLS.md`.

### Adicionado — Fase 19: hot reload

- **`giochi-engine::hot_reload` (feature `hot_reload`)**: `FileWatcher` (notify 6 +
  debounce de 150 ms por caminho), `AssetReloadRegistry` (extensão → prioridade) e
  `HotReloader`, que drena as mudanças dentro do frame. O callback do `notify` só
  encaminha para um canal: SDL e os registros de recurso não são `Send` (ADR-047).
- **Textura recarregada no mesmo handle**: `RenderContext::reload_texture`,
  `reload_texture_path` e `reload_cached_texture`; `TextureRegistry` passa a lembrar o
  arquivo de origem de cada textura. Um arquivo que não decodifica mantém a imagem
  anterior.
- **`Engine::enable_hot_reload`** e `register_hot_reload_handler` (extensão → callback do
  jogo), com `GIOCHI_HOT_RELOAD=0` para desligar e padrão `cfg!(debug_assertions)`.
- **`giochi-engine-3d::hot_reload::ShaderReloader`**: recompila `.vert`/`.frag` e
  recarrega `.obj` no mesmo handle. Um shader que não compila mantém o programa anterior e
  reporta o log do driver. `Program::set_capture` preserva uniformes constantes entre
  recargas.
- **`giochi-engine-lua::watch_script`**: salvar um `.lua` reinicia a VM — globais não
  sobrevivem (ADR-050). `giochi-demo lua <script>` reinicia sozinho.
- `examples/hot_reload_demo.rs` e `docs/HOT_RELOAD.md`.

### Corrigido

- O watcher comparava eventos com o caminho **relativo** que o chamador passou, mas
  `notify` resolve os caminhos e reporta absolutos: a vigilância iniciava, não reportava
  nada e parecia saudável. Os caminhos são canonicalizados na instalação, e o reload de
  textura compara formas canônicas. Dois testes de regressão fixam o comportamento.

## [0.4.0] - 2026-11-13

Validated on an R35S (RK3326 / Cortex-A35, Mali-G31 Panfrost, KMSDRM, Buildroot 2024.02)
as well as on x86_64; see PROGRESS.md for the per-check results.

### Added

- **`model_viewer` example: any Wavefront OBJ, framed automatically.** The 3D examples
  only used the procedural primitives, which made the engine look like it could draw
  nothing else. It always could — `load_obj_mesh` uploads any triangle mesh — but there
  was no example or guide for it. The new example computes the model's bounding sphere
  and places the camera, so a dragon or a level appears framed instead of off-screen.
  `tests/obj_models.rs` generates a torus knot at runtime (4 680 vertices, not a
  primitive) and asserts it loads with UVs/normals and renders textured.
- **`giochi_mesh_create`: C can build its own geometry.** The ABI could only load an OBJ
  or create a cube, so a C game had no way to draw terrain or anything generated at
  runtime. The new function takes a `GiochiVertex3D` array (40 bytes, public layout) plus
  `u32` triangle indices, and rejects out-of-range indices and non-finite positions with
  a message instead of a GPU out-of-bounds read or a black frame.
- **Zero or non-finite normals no longer reach the shader.** `normalize(vec3(0.0))` is
  undefined in GLSL ES 1.00: on the AMD driver measured here it renders ambient-only
  grey, and on others it produces `NaN` and a black surface — with no GL error either
  way. `create_mesh`, `giochi_mesh_create` and the OBJ loader now run one shared
  `mesh::prepare_normals`: a zero/non-finite normal is derived from the triangles and a
  non-unit one is renormalised. `obj_loader` lost its private copy of that logic.
- **OBJ loader hardening.** A non-finite vertex position is refused with the file name
  and the vertex index instead of producing an empty frame; a `NaN` normal is derived
  rather than passed through.
- **`Texture3D::from_file` no longer panics on a non-UTF-8 path.** `sdl2`'s
  `LoadSurface::from_file` does `to_str().unwrap()`, so the check happens before the call
  and returns `Error3D::InvalidArgument`. The 3D crate also opens SDL_image itself
  (probing PNG/JPEG) instead of relying on the 2D engine having done it.
- **Textures on 3D meshes.** `RenderContext3D::create_texture` (file) and
  `create_texture_from_rgba` (procedural) upload a GL texture, and
  `draw_mesh_textured` binds it to `u_texture` (unit 0) with a tint. NPOT images get
  `CLAMP_TO_EDGE`/bilinear and POT ones get `REPEAT`/mipmaps, which is what GLES 2.0
  allows. The C ABI gains `giochi_gl_texture_create`, `_create_rgba`, `_destroy`,
  `_width`, `_height` and `giochi_renderer3d_draw_mesh_textured` — the contract named
  `giochi_gl_texture_create`/`_destroy` since part II, but they had never been
  implemented, so the `textured` shader had no way to receive a texture.
  `cube_demo --texture <image>` demonstrates it, and `tests/textures_3d.rs` proves both
  halves of a two-colour texture reach the framebuffer.
- **`mdns_smoke` example: discovery across two machines.** Announces with
  `Anunciante` on one side and browses with `Descoberta` on the other, with `--ip` to pin
  the interface when the host has several. It exists because one-machine discovery proves
  the API and not the network: mDNS sends to a multicast group **on a specific interface**,
  and a socket without `IP_MULTICAST_IF` leaves by the default route and is seen by nobody.
  Measured both directions between a PC and an R35S over USB-Ethernet.
- **`docs/REQUISITOS-IMAGEM.md`**: what the device image must provide, measured, with the
  command that verifies each line — including the items it does **not** provide, and the
  decisions the image team has already taken (device groups postponed until there is a
  non-root consumer; headers shipped through `make sdk`).
- **`loopback_smoke` example: the network, end to end, on the target.** A real host and a
  real client on one machine exercise handshake, input with the camera, AOI filtering and
  opaque global state, and exit non-zero on the first failure so it can gate a device run.
  It is an example rather than a `cargo test` binary because libtest links
  `pidfd_spawnp@GLIBC_2.39` and the R35S ships glibc 2.38: the harness does not start
  there, while a plain binary links only what the device provides.
- **Networking (`giochi-net` + C ABI part IV).** Host-authoritative UDP transport with
  interest management, optional `laminar` reliability/ordering and optional mDNS
  discovery. ABI v4 adds 15 `giochi_net_*` functions and four `GiochiNet*` structs;
  see `docs/REDE.md` and `docs/C_ABI_CONTRACT.md` §16–§19.

### Changed

- **The 3D integration tests honour an existing `SDL_VIDEODRIVER`** instead of always
  forcing `offscreen` (`tests/common::set_headless_driver`). A console's SDL2 exposes
  KMSDRM only, so forcing `offscreen` made every test skip there while still reporting
  success; with this, the same suite runs on the device with `SDL_VIDEODRIVER=kmsdrm`,
  and CI behaviour is unchanged because the default is still `offscreen`.
- **`scripts/hardware-check.sh`** gains `--features`/`--no-default-features` (so it can
  build against the device's own SDL2 with `sdl2-system`), runs `model_viewer` and
  `loopback_smoke`, and checks the textured cube by counting distinct colours in the
  captured frame — a texture that never binds renders a flat quad, which no log reports.

### Fixed

- **The declared MSRV was 1.82 and is now two measured numbers: 1.86 and 1.88.** ADR-033
  measured 1.82 against `mlua` 0.10; the dependency later moved to 0.12, whose `mlua-sys`
  0.13 is an edition-2024 manifest that any cargo below 1.85 cannot even parse. Declaring
  1.88 workspace-wide was the first attempt and it was wrong: Alpine 3.22, the current
  stable, ships **rustc 1.87**, so the engine and the C ABI would have been declared
  unsupported because of an *optional* binding. `[workspace.package] rust-version` is a
  default, not a ceiling — the four core crates now declare **1.86** (`criterion` 0.8 as a
  dev-dependency is the constraint; `glam` 0.34 needs only 1.85) and only
  `giochi-engine-lua`/`giochi-demo` declare **1.88**. Verified with `cargo +1.86.0 test`
  on the four, `cargo +1.87.0 check -p giochi-engine-lua` ("requires rustc 1.88") and a
  full Alpine 3.22 build of the four against the distribution's own SDL2 (ADR-046).
  `clippy.toml` lost its `msrv` key so clippy reads each crate's own floor — which also
  caught the next point.
- **A clippy-driven refactor silently raised the MSRV.** `chunks_exact_to_as_chunks` fired
  across the workspace and the call sites were converted to `as_chunks`; `slice::as_chunks`
  stabilised in **1.88**, so a style fix raised the floor of every crate it touched. The
  1.86 build caught it (`E0658`); the conversions were reverted and the lint is now
  correctly silent in the 1.86 crates and correctly firing in `giochi-demo`.
- **`scripts/install-deps.sh` installed `clang` and `libclang-dev` for a `bindgen` that is
  never compiled.** `sdl2-sys` 0.38 runs bindgen only under its `use-bindgen` feature,
  which nothing here enables (`cargo tree -i bindgen` matches nothing), so the packages
  cost ~100 MB and were the hardest requirement to meet on a musl distribution. The
  script now also refuses politely on a non-`apt` system instead of failing inside
  `apt-get`, and the README documents what is Debian-specific and what is not.
- **mDNS announcement failed on any device without a default route.** `ip_anunciavel()`
  discovered the outbound address by `connect()`ing a UDP socket to a documentation
  address, which the kernel answers with `ENETUNREACH` when there is no default route —
  exactly the console tethered to a PC, and any isolated LAN. It worked on every
  developer machine and failed on the R35S. It now falls back to enumerating interfaces
  (`if-addrs`, behind the existing `mdns` feature, so the default build keeps zero
  dependencies) and picks the first non-loopback, non-link-local address. Loopback is
  still refused: an announcement there exists in the register and nobody can connect.
- **The C client could not read the host's global state.** `giochi_net_broadcast` had
  no client-side counterpart, so the wave/tower/boss bytes were discarded by
  `giochi_net_pump`; `giochi_net_poll_global` now delivers them.
- **`giochi_net_host_create(0)` used the fixed default port** instead of delegating to
  the OS. Two hosts could not coexist, and concurrent tests raced for port 47721; port
  0 now binds an ephemeral port as the header and the contract already promised.
- **`giochi_net_poll_snapshot` returned the same snapshot forever** instead of
  `GIOCHI_NET_AGUARDE` until a new tick arrived.
- **`giochi_net_set_camera_pos` overrode every subsequent input**, not only the next
  one as documented; the override is consumed by the next `giochi_net_send_input`.
- **A client that never received a handshake stayed `Conectando` forever.** The host
  timeout now applies to that state as well.
- **A host could reuse a live player id when the `u8` counter wrapped**; ids in use are
  skipped.
- **The network decoder reserved the enemy count from the wire** before checking the
  datagram length, so a 9-byte packet could request hundreds of KB.
- **mDNS discovery could select `127.0.0.1`** or a link-local IPv6 address, neither
  reachable from another device.
- **`Mat4::look_at` accepted a non-unit `up` and non-finite cameras.** glam 0.34
  requires a normalized `up` (it panics with `glam_assert` and scales the view basis
  otherwise), and `NaN` produced a `NaN` matrix instead of the documented error.
- **The C ABI header still announced version 3** while `GIOCHI_ABI_VERSION` was 4.

## [0.3.1] - 2026-11-09

### Fixed

- **`sdl2-system` did not work from a 3D consumer, and the caller could not fix it.**
  `giochi-engine-3d` depended on `giochi-engine` without `default-features = false`, so
  cargo's feature union re-enabled the core crate's default `sdl2-bundled` no matter
  what was requested. `sdl2-sys` gives `bundled` priority over `use-pkgconfig`: the
  build ran CMake and ignored pkg-config even with `--features sdl2-system`, which
  broke the cross-compile path (no CMake on a consumer, no toolchain) and defeated the
  point of linking the SDL2 that the console image already ships. The fix is
  `default-features = false` plus explicit forwarding, applied to every consumer-facing
  crate — `giochi-engine-3d`, `giochi-engine-capi` (the one that ships to the console),
  `giochi-engine-lua` and `giochi-demo` — with `default = ["sdl2-bundled"]` so nothing
  changes for callers that ask for nothing. `scripts/check-features.sh` asserts the
  actual resolution from `cargo tree` (default → `bundled`, `sdl2-system` → pkg-config,
  never both), CI runs it and also compiles `giochi-engine-capi` against the system
  SDL2, and `docs/CROSS_COMPILE.md` documents the invocation including the
  `PKG_CONFIG_ALLOW_CROSS`/`PKG_CONFIG_LIBDIR` requirements.
- **The performance gate never reached the comparison.** `cargo bench -p giochi-engine`
  also runs the libtest bench target generated from `src/lib.rs`; libtest rejects
  criterion's `--warm-up-time`, `--measurement-time` and `--sample-size`, so the job
  failed with `error: Unrecognized option: 'warm-up-time'` on every push. Both the
  branch and the base-branch runs now name the `sprites_2d` and `engine_overhead`
  targets explicitly.

## [0.3.0] - 2026-11-09

### Fixed — release audit

The audit behind this release covered the new 3D paths, the C ABI lifecycle and the tests
themselves.

- **The upscale pass left depth writes disabled.** `Upscaler::blit` called
  `glDepthMask(GL_FALSE)` and never restored it. `glClear(GL_DEPTH_BUFFER_BIT)` is
  masked by that flag, so from the second scaled frame on the depth buffer was neither
  cleared nor written: geometry from the previous frame occluded the scene and anything
  drawn behind it disappeared. The mask is restored after the blit and set
  unconditionally in `GlState::apply`; `tests/upscale.rs` renders a second frame with
  geometry behind the first and fails against the old code.
- **The instancing fallback drew a different picture.** On a driver with no instance
  extension, `draw_instanced` uploaded `u_model` per copy, but the instanced shader
  deliberately has no `u_model`: the copies were transformed by stale generic attribute
  values and mostly vanished. The fallback now sets the four per-instance matrix
  attributes before each draw, and a non-instanced program is drawn one instance per call
  instead of being forced through the single-call path. `GIOCHI_FORCE_NO_INSTANCING=1`
  makes the path testable and CI compares it against the loop.
- **`last_instanced_draw_calls` reported 0 on that fallback**, although the frame issued
  N draws. The count now lives on the render context and is set on both paths.
- **A double `giochi_engine3d_destroy` was a double free.** The guard only rejected a
  non-NULL pointer that differed from the live one, so a second call with the stale
  pointer skipped the check and ran `Box::from_raw` again. The pointer must now equal the
  live one; a second call is rejected with `GIOCHI_ERROR_INVALID_HANDLE`.
- **`--quadro` on `mini_fps --scale` captured the wrong region.** The read asked for the
  low-resolution render size after `read_pixels` had already blitted the full frame to the
  window, producing the bottom-left corner of the picture. It now uses the window's
  drawable size.
- **The GL integration tests were silently skipping.** SDL allows one `EventPump` per
  process and Cargo runs each test binary's tests in parallel, so only the first test in
  `context_smoke`, `instancing`, `lighting`, `mesh_pipeline`, `static_batch` and
  `upscale` ever ran; the rest reported "no GL driver" and passed without executing. The
  helpers now hold a per-binary lock, the `rust_ffi_3d` helper waits for the pump, and
  every test runs. Making them run exposed two latent test bugs (a window dropped before
  its framebuffer was read — a segfault — and the upscale helper presenting the frame
  before drawing) and three wrong pixel thresholds, all fixed.
- **A panic on absurd texture dimensions.** `width * height * 4` was computed with
  unchecked `usize` arithmetic (and `width + 2` on the atlas packer), so a caller could
  panic a debug build instead of getting `InvalidArgument`. Both now use checked
  arithmetic and return an error/`None`.
- **A 1 ns fixed timestep hung the loop.** `GameLoop::with_fixed_timestep` accepted any
  positive finite value; a sub-microsecond step makes `advance` iterate hundreds of
  millions of times for one frame. It now refuses anything below 1 ms (1000 Hz), the
  documented ceiling of `EngineConfig::target_fps`.
- **A fast mouse click could be invisible.** `MouseState::release` removed the same-frame
  "pressed" edge that `KeyboardState::release` deliberately keeps, so a menu polling only
  presses missed a click that went down and up between frames.

Also fixed: a colour texture leaked when the upscale depth renderbuffer allocation
failed, and stale documentation claiming the C ABI was version 1/2, that
`giochi_engine::ABI_VERSION` was the whole C ABI version, or that `--quadro` captured
before presentation in the 2D demo.

### Added — phase 15: profiler and debug overlay

**The engine can now be measured before it is optimized.** A new `profiling` feature
adds `perf::{Profiler, FrameStats, FrameTimeSummary, FrameCounters}` and a `DebugOverlay`
toggled with `F1`. The overlay shows FPS, frame time and p99 over the last 60 frames,
CPU time, draw calls, sprites, meshes, vertices, per-system times (`update`, `render2d`,
`render3d`, `audio`) and RSS from `/proc/self/status`. It is drawn with `sdl2::render`
from an authored 5x7 bitmap font — no egui, no TTF file, one persistent texture
updated at 1 Hz — so it works on the KMSDRM path.

Without the feature the profiler compiles to no-ops and the renderers do not touch their
counters. On the 1000-sprite baseline the feature costs ≤1.1 % on x86_64 and 1.94 % on
the PX30 console (measured; budget 2 %).
`giochi-demo/examples/profiler_demo.rs` is the N-sprite baseline for phase 16, and
`docs/PERF_LOG.md` records the numbers, the method and the pending ARM64 validation.
See ADR-042.

### Added — phase 16: 2D sprite batching and a texture atlas

**The 2D renderer now draws a sprite scene in one call instead of one call per sprite,
without changing a line of game code.** `RenderContext::draw_texture` queues its quad
into a `SpriteBatch` and `flush_batch` issues one `SDL_RenderGeometry` per run of
consecutive quads that share a texture. Runs are never reordered: SDL's 2D renderer has
no depth buffer, so sorting by texture would change what overlapping sprites look like.
`present`, `read_pixels`, `clear`, every unbatched primitive and `Engine`'s render scope
flush automatically, so nothing can observe a half-queued frame. The public API is
unchanged (R12) and so is `giochi.h`; C consumers get the speed-up for free.

`TextureAtlas` packs several images into one texture with a 1 px padded shelf layout
(`from_images` for files, `from_rgba_images` for generated content), and
`SpriteBatchConfig` exposes the batch limit. `draw_texture_immediate` keeps the old
`SDL_RenderCopy` path for callers that want it.

Measured (detail in `docs/PERF_LOG.md`): 1000 sprites go from 1000 draw calls to 1 on
every backend. `opengl` runs the phase-15 scene at 2390.8 → 6765.5 FPS (`render2d`
0.403 → 0.131 ms, 3.08x); the criterion benchmark measures 737 → 191 µs (3.86x). On the
PX30 console `render2d` at 20000 sprites drops 28.495 → 22.853 ms, and a scene of ten
interleaved textures goes from 10.8 to 58.6 FPS at 5000 sprites once the images live in
an atlas (5.4x). On SDL's `software` renderer with the whole field visible, batching
costs 3.1 % at 1000 sprites — that backend's geometry path is a triangle rasteriser
while its `RenderCopy` is a fast blit — which is inside the 10 % budget, recorded with
its cause, and avoidable with a batch of 1. See ADR-043.

### Changed — phase 16: two `RenderContext` methods now take `&mut self`

`read_pixels` and `destroy_texture` must flush the pending batch before they touch the
target or free a handle — otherwise a queued sprite would be read as missing or would
silently disappear. Flushing writes to the canvas, so both now take `&mut self`.
Callers holding `&RenderContext` need `render_mut()`. **The C ABI is unchanged**: no
`giochi.h` function signature moved (`scripts/gen-header.sh --check` verifies it), and
`giochi_render_draw_texture` still means what it did. This is the only Rust-level
signature change in the phase, and it is intentional rather than incidental: the
alternative (taking `&self` and documenting "call `flush_batch` first") makes a
correctness requirement that the compiler can enforce into a footnote.

### Added — phase 16: `profiler_demo` measurement flags

`--textures N`, `--use-atlas`, `--immediate`, `--centred-camera`, `--sprite-size N` and
`--batch-max N`, plus `renderer=`/`accelerated=` in the machine-readable line. The
`--immediate` arm is the pre-phase-16 path and `--centred-camera` reproduces the
phase-15 scene, so the before/after tables come from one binary. The demo's default
camera is now pinned to the viewport centre; the old default centred the world origin
and left three quarters of the sprite field off-screen, which the earlier baseline
silently measured.

### Added — phase 17: 3D instancing, static batching and upscaling

**A 3D scene of identical objects is now one draw call.** `RenderContext3D::draw_instanced`
takes a mesh, an instance shader and a slice of matrices, and issues a single
`glDrawElementsInstanced`-class call instead of one per object. It returns the number of
backend draw calls it actually made — 1 when the driver can instance, `instances.len()`
when it cannot — so the fallback is measurable rather than inferred.

The detection covers three providers and runs once at context creation: GLES 3.0 core,
`GL_ANGLE_instanced_arrays`, and `GL_EXT_instanced_arrays`. **The phase plan named ANGLE;
neither the PX30 nor the x86_64 development machine exposes it** — both have
`GL_EXT_instanced_arrays`, so a detector written to the plan would have silently fallen
back on every machine available.

`StaticBatch`/`StaticBatchBuilder` combine meshes that share a shader into one buffer by
baking their transforms, for scenery that never moves. `set_render_scale(Some(0.75))` renders into a smaller framebuffer and stretches the
result over the window with a bilinear pass; it is bounds-checked, falls back to full
resolution on a bad value or a refused framebuffer, and reports the low-resolution size
through `drawable_size()` so the camera's aspect ratio follows.

Measured (`docs/PERF_LOG.md`): `mini_fps` goes from 103 draw calls to 4 with 100
instanced cubes (the field itself 100 → 1), 4391.7 → 25776.0 FPS on x86_64 (**5.87x**)
and 12.19x in the criterion benchmark at 100 cubes. On the PX30 the loop arm stops
holding 60 FPS between 100 and 1000 cubes while the instanced arm still holds it at 2000.
Upscaling gives **+61 %** at 0.75 on the PX30 (5000 cubes, 30.0 → 48.4 FPS) and **−30 %**
on a discrete GPU, where the frame is submission-bound and the extra pass is pure cost;
both are recorded. See ADR-044.

`mini_fps` gained F2 (instancing on/off), F3 (100/75/50 % scale), a statically batched
scene, and `--instanced`/`--loop`/`--scale`/`--cubes`/`--width`/`--height`/`--bench` for
unattended runs.

### Added — phase 18: C ABI v3 exposes frame statistics

`giochi_engine_frame_stats(&stats)` and `GiochiFrameStats` (120 bytes, alignment 8) give
a C host the same per-frame numbers the debug overlay shows: `frame_time_ns`,
`cpu_time_ns`, `update_ns`, `render2d_ns`, `render3d_ns`, `audio_ns`, `fps`,
`draw_calls`, `sprites_drawn`, `meshes_drawn`, `frames`, `vertices_uploaded` and
`bytes_uploaded`. `GIOCHI_ABI_VERSION` moves 2 → 3.

It is purely additive: **every signature from parts I and II is unchanged**, and a
consumer written against version 1 or 2 keeps working — which the test suite now
demonstrates rather than claims, since `c_smoke_3d.c` and `python_smoke_3d.py` were
written against version 2 and needed only their version assertion relaxed to `>= 2`.

The struct is a *projection* of the Rust `FrameStats`, not the same type, so an internal
measurement added to the engine cannot widen the C ABI: the conversion is an explicit
`From` that fails to compile until someone decides whether the new field belongs. All
fields are zero when the library is built without the `profiling` feature (ADR-042);
`frames` distinguishes "no frame measured" from "a frame of zero length", and the call
succeeds either way. See ADR-045 and part III of `docs/C_ABI_CONTRACT.md`.

### Changed — phase 18: the release payload is much smaller

Binary size, not speed, is what this phase bought, and it was measured rather than
assumed:

| Binary | Before | After | Δ |
| --- | --- | --- | --- |
| `mini_fps` (x86_64) | 2 073 496 B | 1 574 288 B | −24.1 % |
| `profiler_demo` (x86_64) | 719 648 B | 487 480 B | −32.3 % |
| `giochi-demo` (x86_64) | 2 909 960 B | 2 300 368 B | −20.9 % |
| `mini_fps` (aarch64) | 2 024 560 B | 1 381 360 B | −31.8 % |

`[profile.release]` is now `lto = "fat"` plus `strip = "symbols"`. On ARM64 the stripping
is 25.3 % of the win and the code generation the other 8.7 %. Frame rates did not change
within noise on either machine (5-run interleaved medians are in `docs/PERF_LOG.md`).

`panic` stays **`"unwind"`**. The C ABI contract guarantees that no Rust panic crosses the
boundary, which `catch_unwind` implements; `abort` would remove the ability to catch and
cost roughly 5 % of the size saved. A build that embeds this engine should not die
because a bug was hit inside it.

### Changed — phase 18: console builds are compiled for the console's CPU

`cortex-a35` with `+crc,+aes,+sha2`, selected with `GIOCHI_TARGET_CPU`; see
`docs/CROSS_COMPILE.md` for the table. Two things the plan specified were not usable:

- `-C target-cpu=native` cannot work in a cross build — the compiler runs on the host.
- `+lse` was **rejected**: it is ARMv8.1 and the PX30's Cortex-A35 is ARMv8.0-A, and the
  device's `/proc/cpuinfo` lists no `atomics`. Enabling it would have produced a binary
  that dies with `SIGILL` on the first `Arc::clone`.

`.cargo/config.toml` alone was also not enough: cargo ignores a config file's `rustflags`
whenever `RUSTFLAGS` is set, and the cross-build script sets it. The script now passes the
flags itself, and `docs/CROSS_COMPILE.md` documents how to confirm what the compiler was
actually told.

### Added — phase 18: a performance gate that cannot flake, and benchmarks

`tests/perf_regression.rs` asserts quantities that are identical on every machine: **0
allocations** per steady-state frame (empty, and with 512 batched sprites) counted with a
wrapping global allocator, and exactly `ceil(sprites / max_sprites)` draw calls for 5000
atlas sprites. Wall-clock assertions were rejected for the blocking gate because a shared
CI runner measures the runner; time appears only as a 16.67 ms empty-frame ceiling with
66x of headroom. It runs in CI with and without the `profiling` feature.

`benches/engine_overhead.rs` measures what the engine charges per frame — `present` alone,
a full empty `step`, and the same with the overlay on — so a regression in the frame budget
can be attributed to the engine instead of to whatever content was on screen.

`.github/workflows/perf.yml` runs the deterministic gate as blocking, and compares
criterion medians against `main` built in the same job on the same runner
(`scripts/perf-compare.py`, 10 %). Comparing against numbers recorded on a different
machine is how benchmark CI earns a reputation for lying.

### Fixed — phase 18: `flush_batch` allocated once per frame

The new gate found it on its first run: `SpriteBatch::flush_runs` returned a
`Vec<RunView>`, so every flush since phase 16 collected a fresh vector.
`flush_runs` now returns an iterator and `flush_batch` destructures `self` so the
borrow of `batch` can coexist with `textures` and `canvas`. Zero allocations per frame in
both measured paths.

## [0.2.2] - 2026-11-08

### Fixed — a sixth audit found one more

This pass covered the command-line surface of the shipped 2D binaries.

**A mistyped frame limit still meant "run forever".** The second audit fixed this in
the three 3D examples; the shipped 2D binaries had been left with the old parser, where
`--frames=3oo` silently became "no limit" — an unattended run that never terminates, and
on a console a black screen with no message. `giochi-demo` (the binary the release
publishes and the device runs), `mini_game` (the reference game every validation script
drives), and `audio_test`, `input_test`, `moving_sprite` and `hello_rect` now reject
unknown flags, missing values and non-numeric values, naming the flag and the value.
`giochi-demo --frames=3oo` now prints `erro: --frames expects a number, got '3oo'` and
exits 1. The demo's parser carries seven tests, including the rule that everything after
`lua` belongs to the script and is never validated as engine flags.

## [0.2.1] - 2026-11-08

### Fixed — a fifth audit found two more

This pass read the scene lifecycle at the C boundary and the asset loader.

**A panic inside `giochi_engine_run_scene` wedged the scene handle forever.** `guard`
turns a panic into `GIOCHI_ERROR_INTERNAL`, which is right — what was wrong is everything
after it. The unwind skipped the line that clears the scene's `running` mark, so the handle
refused `giochi_scene_destroy` and every further run, with no reset anywhere; and it skipped
`run_loop`'s stack cleanup, so the adapter stayed on the stack with `on_stack == 1` and the
deferred `on_exit` was never delivered. A `Drop` guard now clears the mark on every exit
path, and `run_loop` catches the panic internally, empties the stack and delivers the exits
**before** recording the error — the message comes last because the user's `on_exit` may
call `giochi_*` functions, and every one of those clears the error on entry. This is the
same class of bug as the run-in-progress mark, fixed the same way.

**An asset that changed size between `stat` and `read` panicked.** `read_asset` copied with
`buffer[..bytes.len()]` after sizing the buffer from a stale `asset_size`, so a file that
*grew* between the two syscalls produced `range end index out of range` — a panic in safe
code, reachable from C (`giochi_asset_read`) and from the Lua host. `read_asset_vec` had the
same race acknowledged only by a `debug_assert`, which the shipped release build compiles
out. Both now verify the read length against the statted size and return `GIOCHI_ERROR_ASSET`
("changed size between stat and read") instead.

### Fixed — a fourth audit found six more

This pass read the parts the first three never opened: the Lua value conversions, the 2D
input snapshot, the core frame loop's clock, and the tuning path of the balance game. It
also started from a test that was failing in this tree, which is how the first one below
surfaced.

**Every run began by simulating up to a quarter-second that never happened.** `run_current`
did not restart `FrameClock`, whose `last` is set in `Engine::new`. So the first `tick()` of
a run reported everything between construction and the loop — window and renderer creation,
opening the mixer, and every asset the caller loaded before starting — and that was
integrated as if it had been a frame. A 3-frame run after 100 ms of set-up reported **13**
fixed steps and 0.131 s of gameplay. On a console that is the ball already rolling, the
player already fallen, and a first `fps()` figure that is fiction. The scene-transition path
already reset the clock for exactly this reason; the start of the run is the same event and
had been missed.

**A Lua script could crash the host with a colour string.** `parse_hex_color` matched on
`digits.len()` — a **byte** count — and then sliced with byte ranges. `"日日"` is 6 bytes
and 2 characters, so it passed the `6 | 8` arm and the slice at `0..2` split a character:
`byte index 2 is not a char boundary`, a Rust panic raised from inside a callback. The
binding's own design note says a script gets errors, not crashes. The string is now checked
to be ASCII hexadecimal before it is sliced, which is what a hex colour is by definition.

**A quit on one thread stopped another thread's engine.** `QUIT_REQUESTED` was a
process-global `AtomicBool` while the engine is thread-local (ADR-012), so two threads each
owning an engine shared one quit flag: `giochi_engine_request_quit` on thread A ended
thread B's loop, and inside a callback `giochi_engine_is_running` answered from the other
thread's state. This is the identical defect `RUN_IN_PROGRESS` had, found the identical way
(a test asserting another thread cannot see this thread's flag) — and the comment beside
`RUN_IN_PROGRESS` had been pointing at it since that fix.

**Held keys and buttons never came back after the window lost focus.** SDL delivers no
`KeyUp` for a key held when focus is taken away, and the second audit had already changed
`apply_event`'s catch-all without noticing that `WindowEvent::FocusLost` fell into it. A
player who alt-tabbed mid-stride kept walking for the rest of the process's life, and a
held mouse button kept reading as a drag. `FocusLost` now clears both snapshot's held state
and deliberately does **not** synthesise release edges: a game bound to "release to jump"
would fire it on an alt-tab, and the engine cannot tell the two apart.

**`BalanceConfig::sanitised` guarded one field of eight, and its own doc was wrong.** It
claimed `fixed_step` "is the one that matters", which a test disproved. `fall_duration: 0.0`
— the obvious spelling of "respawn immediately" — never satisfies the `fall_timer > 0.0`
that decrements it, so the ball never respawned, stayed off the board, and `falls` climbed
**once per frame** (77 and counting after one idle second). `ball_radius: 0.0` divided the
rolling angle to infinity and made the spin quaternion `NaN`, which draws an invisible
ball. `platform_size: -4.0` made the ball "fallen" while still at the centre — no round
ever started — and `0.0` made `edge_proximity` a `0/0`. A `NaN` `damping` poisoned the
velocity and then the position. Every field is now brought into a runnable range, with a
warning per substitution, and `Ball::has_fallen`/`edge_proximity` no longer trust a config
that did not come through `sanitised`.

**The light let a `NaN` ambient through.** `DirectionalLight::sanitised` used
`ambient.clamp(0.0, 1.0)`, and `f32::clamp` returns `self` for `NaN` — unlike `f32::max`,
which is why `specular` and `shininess` were already safe. The `NaN` reached
`u_ambient_strength`, `gl_FragColor` became `NaN` for every fragment, and the frame went
black: exactly the failure the function documents itself as preventing. It is reachable from
C, where `GiochiDirectionalLight` has no constructor and a forgotten field is whatever the
stack held. All three scalars are now made finite, with a finite ceiling on `specular` and
on the exponent.

Also repaired: `giochi-engine-lua/tests/lua_smoke.rs` asserted that `quit()` stops the run
in **at least 3 display frames**, which is not a property of the code — `update` runs per
fixed step and a frame absorbs every step its elapsed time covers, including the first
frame's work. It failed on this machine at 2 frames, where the first `present` cost ~120 ms.
It now asserts what the contract says: the quit condition fired (`update` ran at least 3
times) and the run stopped far short of the 500-frame limit.

### Added — `giochi_renderer3d_set_light`

Phase 13 introduced `BuiltinShader::Phong`, whose one input is a light. Part II shipped
without a function to set that light, so a C consumer got the engine's default sun and had
no way to move it: the shader was advertised, the struct was in `giochi.h` and the contract,
and the function that connects them did not exist. `docs/C_ABI_CONTRACT.md` had already
fixed the C form in §9.4a, so this is the implementation of something already specified
rather than a signature invented now.

```c
int32_t giochi_renderer3d_set_light(GiochiEngine3D* engine,
                                    const GiochiDirectionalLight* light);
```

The light is engine state, not a per-draw argument, for the same reason `draw_mesh` keeps
`GiochiColor3D` by value: GLES 2.0 uniform limits make it cheaper to upload once per change.
Sanitising happens on entry exactly as the Rust `RenderContext3D::set_light` does, so a
caller cannot produce a black frame by leaving `shininess` at zero (`pow(x, 0)` is 1
everywhere) or by passing a zero-length direction (which normalises to NaN).

`GiochiDirectionalLight` was **also missing from the generated header** even though it was
in the contract and `giochi.h` claimed to be the contract. `cbindgen.toml` did not list
`giochi-engine-3d` in `include`, so the type was never emitted. Both are covered now:
`c_smoke_3d.c` static-asserts `sizeof(GiochiDirectionalLight) == 88` (and 28/32 for
`GiochiVec3`/`GiochiColor3D`), so the *C compiler* is what checks the layout in §9, and
`python_smoke_3d.py` passes one across the boundary from a second FFI implementation.
Verified to fail against the old header: it does not compile.

### Fixed — a CI failure that was a real bug, not a flake

`unknown_handles_are_reported_not_crashing` started failing on CI and passing locally,
which is the shape of a flake and was not one. `RUN_IN_PROGRESS` — the flag that refuses a
re-entrant `giochi_engine_run` — was a **process-global** atomic while the engine itself is
thread-local (ADR-012). Two consequences:

* a run on thread A made thread B's `giochi_engine_run_scene` fail with "already running on
  this thread" — false, and nothing the caller could act on;
* the capi's own tests raced each other, because one test entering a run flipped the flag
  while a parallel test asserted an unrelated error code. That is how it surfaced.

The flag is now thread-local, and the set/reset pair became a scope guard: a panic inside
the loop used to unwind past the reset and leave the thread permanently "running", after
which every later run and step was refused as re-entrant with no way to recover. Two
regression tests cover both — a run on another thread, and a panic inside one — and both
were verified to fail against the old code.

### Fixed — a second audit found four more

**A 2D engine and a 3D engine could not coexist, and said so in the wrong language.** Both
create paths ask SDL for video initialisation, and SDL allows one `EventPump` per process,
so whichever came second failed with `an `EventPump` instance is already alive` — an
internal type the caller has never used, and no statement of the rule that applies
(ADR-037: a renderer is picked, not mixed). Each side now refuses with a message naming the
rule and the call that would fix it. Asserted from C in both directions.

**The 3D C ABI dereferenced any non-NULL pointer.** `giochi_engine3d_begin_frame`,
`_end_frame`, `giochi_renderer3d_clear` and `_draw_mesh` checked only for NULL, under a
`SAFETY` comment claiming the pointer was "asserted to be the thread's current engine by the
same rule the other functions use" — a check that did not exist. Because `create` refuses a
second engine per thread there is exactly one valid pointer at any moment, so it can be
compared: a stale or foreign pointer now yields `GIOCHI_ERROR_INVALID_HANDLE` instead of a
use-after-free.

**`release_all` reported success when a resource had leaked.** It answered "are the
registries empty", which is a different question from "were the GL objects deleted": a
caller holding an `Rc` clone made `destroy_*` log a leak while the entry disappeared
anyway. It now counts the references first and returns `false` when any will leak — the
behaviour its own documentation already promised.

**A mistyped argument in the 3D examples meant "no frame limit".** Unknown flags were
ignored and an unparseable number became `None`, so `--frames=3oo` produced an unattended
run that never terminates — a CI job timeout rather than a message. `--frames`,
`--trace`, `--obj` and `--quadro` now reject a missing or malformed value, unknown flags
are an error, and the message lists the flags actually accepted instead of pointing at a
`--help` that does not exist.

### Fixed — an audit found four real defects

**Every 3D mesh and shader leaked its GL objects.** `destroy_mesh` and `destroy_shader`
read the resource with `HandleRegistry::get`, which **clones** the `Rc`, and then asked
`Rc::try_unwrap` for ownership — with a strong count of two that can never succeed. The
registry entry disappeared, the VAO, VBO, EBO and program stayed alive in the driver, and
the only trace was a `log::warn!` that no example initialises a logger to show. The
examples printing `released: 0 meshes and 0 shaders left` were counting registry entries,
so they read as confirmation of a cleanup that had not happened. `release_all` had the
same bug, being built on the same two calls. A new `HandleRegistry::take` removes and
returns the sole reference; `remove` is gone, because it is the shape that invites the
mistake. Regression test: `destroying_a_resource_really_deletes_its_gl_objects` asks the
driver with `glIsBuffer`/`glIsProgram` before and after, and was verified to fail against
the old code.

**`destroy_sound` freed a `Mix_Chunk` that could still be playing.** SDL_mixer keeps the
chunk pointer for as long as a channel plays it, so dropping it mid-playback is a
use-after-free in the mixer thread — garbage audio, then a crash. `destroy_music` had
always halted first; the sound path had been missed. It now halts the effect channels
first, and the doc explains why that has to be all of them: the `sdl2` crate cannot say
*which* chunk a channel holds.

**A `fixed_step` of zero or less hung the balance game forever.** `BalanceConfig`'s fields
are public and `BalanceGame::update` loops `while accumulator >= fixed_step`, subtracting
the step: zero never progresses and a negative one raises the accumulator, so the game
froze with no error and no frame. `BalanceConfig::sanitised` clamps it to at least 1 ms and
`BalanceGame::new` applies it.

**`draw_line` bypassed the coordinate guard.** It converted endpoints with `as i32` while
every other draw path in the module goes through `to_sdl_coord`, which maps a non-finite
value to 0 and clamps the rest. Rust's `as` is saturating, so an infinite endpoint became
`i32::MAX`/`i32::MIN` and was handed to SDL's integer line clipping. (`NaN` mapped to 0
either way, so the comment in the fix says so rather than overstating the case.)

Also corrected: `destroy_music`'s doc claimed playback stopped only for the track being
destroyed. It always stops, because SDL_mixer exposes no way to ask which `Mix_Music` is
playing; the code was right and the sentence was not.

## [0.2.0] - 2026-11-07

3D arrives, and with it part II of the C ABI. Nothing in part I changes: a 2D program
built against 0.1.x keeps working, and `giochi_abi_version()` now says 2.

### Added — part II of the C ABI (`GIOCHI_ABI_VERSION 2`)

The 3D engine is an **opaque pointer the caller owns**, unlike the 2D singleton, because it
holds a GL context whose layout has no C representation and changes between releases
(ADR-039).

- `giochi_engine3d_create` / `_destroy` / `_begin_frame` / `_end_frame`.
- `giochi_camera3d_new` / `_look_at`, `giochi_transform3d_identity`,
  `giochi_transform3d_from_translation`. The last two exist because a zeroed
  `GiochiTransform3D` has **zero scale** and draws nothing — the trap a C caller walks into
  and a Rust one cannot.
- `giochi_mesh_create_cube`, `giochi_mesh_load_obj`, `giochi_mesh_destroy`,
  `giochi_shader_builtin`, `giochi_shader_load`, `giochi_shader_destroy`.
  The four that take no engine act on the most recently created engine on the calling
  thread; a second engine on the same thread is refused rather than allowed to retarget
  them (ADR-041).
- `giochi_renderer3d_clear`, `giochi_renderer3d_draw_mesh`.
- `GiochiWindowConfig`, `GiochiVec3`, `GiochiQuat`, `GiochiColor3D`,
  `GiochiTransform3D`, `GiochiCamera3D` in `giochi.h`, with their documented sizes.
- `GIOCHI_SHADER_FLAT`, `GIOCHI_SHADER_TEXTURED`, `GIOCHI_SHADER_PHONG`.

`giochi_renderer3d_draw_mesh` takes a `GiochiColor3D` the contract draft did not have.
A mesh in part II is geometry with no material, so without it every draw would take the
background colour and be invisible. Part II had not shipped, which is exactly when a
contract is allowed to be fixed rather than worked around (contract §10.7).

### Added — 3D rendering (`giochi-engine-3d`)

- GLES 2.0 over EGL, 3.0 opt-in, with the requested-version fix for drivers that ignore
  `SDL_GL_MAJOR_VERSION` (ADR-038).
- `Vec3`, `Quat`, `Mat4`, `Transform3D`, `Camera3D`, `CameraController`.
- Mesh pipeline: cube, plane, UV sphere and OBJ loading, with and without VAOs.
- Directional Blinn-Phong lighting, `DirectionalLight`, `Mat4::normal_matrix`.
- `cube_demo`, `mini_fps`, `ball_balance` — the last one built to measure input latency on
  a real console.

### Changed

- `GIOCHI_ABI_VERSION` is `2`. The rule for a consumer is "at least the version I was
  built for", never equality; `c_smoke.c` asserts it that way so a part I program does not
  break the day a part is added.
- `README.md` and `docs/C_ABI.md` describe both parts.
- `scripts/hardware-check.sh` deploys the 3D examples and the 3D C consumer, and refuses
  to run at all on a battery that cannot carry a session — a brown-out on the PX30 wipes
  the rootfs, which is where the deploy lives.

### Fixed

- `Mat4::transform_point` does not divide by `w` (it mirrors `glam`'s `transform_point3`,
  which asserts an affine bottom row), so on a projection matrix it returned clip
  coordinates that look like ordinary numbers. `Mat4::project_point` divides and returns
  `None` behind the eye; `transform_point` is now documented as affine-only.
- The balance game measured frame work *after* the buffer swap, so every frame was
  charged the vsync wait and the hitch indicator reported the panel refreshing instead of
  the game stuttering. Real cost on the Mali-G31: 1.0 ms p50, 3.8 ms p99.
- Its two latency indicators were outside the camera's field of view on the console's 4:3
  panel, which is narrower than the 16:9 window they were placed against.
- Phase 13's acceptance criterion was unobservable: `mini_fps` drew 2 m obstacles from a
  1.7 m eye, so no top face was ever on screen. It now draws low crates and reports the
  count.

### Added — Phase 13, directional lighting

- `DirectionalLight`: one light per frame, held by the renderer. `#[repr(C)]`, primitive
  members only, with the reserved tail rule R3 requires, so phase 14 can expose it
  without a redesign (`docs/C_ABI_CONTRACT.md` §9.4a pins it at 88 bytes). `set_light`
  sanitises on assignment: a zero-length direction becomes a warning and a fallback
  instead of a NaN the driver renders as black, and `shininess` is floored at 1 because
  `pow(x, 0)` paints a disc rather than a highlight.
- `shaders/phong.vert` / `phong.frag`: GLSL ES 1.00 Blinn-Phong — ambient, diffuse,
  specular, world-space varyings, half-vector specular.
- `Mat4::normal_matrix()`: the inverse-transpose of the upper 3×3, computed on the CPU
  because GLSL ES 1.00 has no `inverse()`. Without it a non-uniformly scaled object
  shades as though it had a different shape.
- `BuiltinShader::Phong` and `BuiltinShader::reads_lighting`.
- `giochi-engine-3d/tests/lighting.rs`: 7 tests that read the framebuffer back and assert
  the shading rather than the call sequence.
- `mini_fps` now draws with Phong and an explicit sun; it prints the light parameters.
- `docs/3D.md` §5.1 "Lighting": the direction convention, the normal matrix, a table of
  every uniform with the symptom of getting it wrong, and how the tests verify it.
- ADR-040 records the three choices that are not obvious: one light per frame, `direction`
  follows the photons, and a CPU normal matrix.

### Fixed — the balance game on the console

Two bugs that only a 640×480 panel could show, both found by running the game on the
PX30 rather than on a desktop.

- **The frame-work clock was read after the swap.** KMSDRM's `end_frame` blocks until
  vsync, so every frame was charged the 16.7 ms it waited: the hitch indicator sat
  permanently on its own threshold and the reported percentiles described the display
  rather than the game. Measured cost on the Mali-G31 is 1.0 ms p50 / 3.8 ms p99, against
  the 16.7 ms it used to claim. `scripts/hardware-check.sh` now fails if the reported p99
  is anywhere near a refresh interval.
- **Both latency indicators were outside the camera's field of view.** The console panel
  is 4:3 and therefore narrower than a 1280×720 window; the hitch cube projected to
  ndc −1.2 and the input cube left the frame at full stick deflection. The camera and the
  marker anchors moved into `game::BalanceView`, and `every_marker_stays_on_screen`
  projects them at both aspect ratios across the whole stick range.
- The `--trace` field is now called `work`, not `dt`, because it is the game's own cost
  and not a frame interval.

### Added — `Mat4::project_point`

A correct projection: divides by `w` and returns `None` for a point behind the eye.
`Mat4::transform_point` does not divide — it mirrors `glam`'s `transform_point3`, which
asserts an affine bottom row — so on a projection matrix it returns clip coordinates that
look like ordinary numbers. That is how the off-screen markers went unnoticed; the
affine-only restriction is now documented on `transform_point`.

### Added — `giochi_engine_3d::game::BalanceView`

The balance game's camera and marker layout, extracted from the example so that "are the
indicators on screen" became a test instead of an opinion.

### Fixed — the phase-13 acceptance criterion could not be observed

The criterion is that a cube's top face reads brighter than a side face. It could not be,
and nothing said so: `mini_fps` drew 2-metre obstacles from a walker whose eyes are at
1.7 m, so every top face sat above the camera and the player only ever saw sides. The
lighting tests asserted the behaviour on a cube they placed themselves, which is a good
unit test and not the acceptance check.

- `mini_fps` now also draws 24 **low crates** (0.6 m, between the obstacles) and reports the
  count, so a top face is genuinely on screen while walking and CI can assert it is.
- `a_crates_top_face_reads_brighter_than_its_side_the_phase_13_acceptance_check` measures
  it with the example's own numbers — crate size, eye height, and the exact light
  `mini_fps` sets — projecting a point on the top face and one on the front face with
  `Mat4::project_point` and sampling a patch around each, rather than guessing where the
  faces landed. Its first version had the two patches 6 px apart, so both sampled the seam
  and reported a blend; the framing is now asserted (`separation > 2 * patch + 2`) and the
  threshold is a ratio (3.3× measured against 1.5× required) rather than a difference.

### Fixed — 3D by the lighting work

- `read_pixels`-based assertions initially passed for the wrong reason: the sample bands
  sat outside the sphere's silhouette, so they compared "lit surface" against "black
  background". The probe is now a patch that is provably inside the silhouette, and the
  camera distance is documented with the arithmetic.

### Added — `ball_balance`, a game for judging input latency

- `giochi-engine-3d::game::BalanceGame`: the balance-board simulation, with no GL in it.
  2D in the platform's own tangent basis, sub-stepped to 1/120 s so a slow frame gives
  the same result as two fast ones. 13 tests pin the direction of each axis, the edge,
  the respawn and the sub-stepping.
- `mesh::primitives::sphere(radius, rings, segments)`: a UV sphere generated in code, so
  the ball costs no asset to deploy. 5 tests, including outward winding on every triangle.
- `examples/ball_balance.rs`: the playable game. A blue cube follows the stick with no
  physics at all, the platform one frame behind it, then the ball — so a delay can be
  attributed instead of merely noticed. A hitch-indicator cube turns amber and red as the
  frame budget is passed. `--frames`/`--trace`/`--auto`/`--quadro`.
- `RenderContext3D::create_sphere_mesh`.
- CI runs the game headless and asserts the ball finished where the script pushed it, plus
  a capture that must contain both a ball and a platform by colour.
- `docs/3D.md` §7: how to read the three indicators and the `--trace` output.

### Fixed — 3D by the balance game

- The X axis of a tilt was inverted: a rotation about +Z by a positive angle raises the
  +X side, so rolling right needs the negative angle. The Z axis was already correct,
  which is what made the asymmetry easy to write and hard to see.
- `ball_balance` read the drawable size from the render context, which only learns it
  inside `begin_frame`; the first frame got the initial `(1, 1)` and `--quadro` wrote a
  1×1 BMP. It asks the window instead.

### Added — 3D, phase 12: first-person camera and `mini_fps`

- `CameraController`: WASD, Q/E, sprint, relative mouse look. Yaw and pitch are stored as
  clamped angles rather than an integrated quaternion, which is what stops the view
  drifting over a long session.
- `AxisInput` decouples the movement axes from the keyboard, so a scripted path drives
  the same code the manual check does. This is not a convenience: `KeyboardState` is only
  populated by real SDL events, and the first `--auto` implementation walked nowhere while
  still printing 60.0 fps and exiting successfully.
- `examples/mini_fps.rs`: textured floor, 24 tilted obstacle cubes, wireframe toggle,
  fps once per second, `--frames`/`--auto`/`--quadro`.
- `RenderContext3D::set_wireframe` and `Platform::sdl_mouse`; `KEY_E`, `KEY_Q` and
  `KEY_LEFT_SHIFT` added to the 2D input module (additive).

### Verified — phase 12 on real hardware (PX30, Mali-G31)

- 300 frames with the frame cap: **60.0 fps** sustained, no GL error.
- 1200 frames uncapped: **57.1 fps** in 21 s, position walking from (0, 1.7, 8) to
  (38.2, 1.7, -101.0).
- A frame captured on the device shows the sky, the floor and the obstacles in depth.

### Verified — phases 10 and 11 on real hardware

Confirmed on the Rockchip PX30 (Mali-G31/Panfrost, Mesa 24.0.0), which is the device
these phases exist for:

- 300 frames at GLES 2 and 200 at GLES 3, no GL error in either;
- the no-VAO path runs (300 frames, no error), which is the path GLES 2.0 embedded
  devices may take and no desktop can exercise;
- 1200 frames in 21 s (**57.1 fps**), 19.9 MB resident;
- a frame captured **on the device** shows the cube 209x209 px, centred at (322,238) on
  a 640x480 panel whose centre is (320,240) — the camera took its aspect from the real
  drawable, not from an assumed 16:9;
- the OBJ loader parses on the device's libc, and a missing file reports its path.

### Added — 3D, phase 11: mesh pipeline

- `mesh`: `Vertex` (`#[repr(C)]` + `Pod`, 32 bytes, interleaved position/normal/uv),
  `Mesh` with a VBO, an EBO and an **optional** vertex array object, plus procedural
  `cube`/`plane` and a `tobj`-based OBJ loader.
- `shader`: `Program` with full `glGetShaderInfoLog`/`glGetProgramInfoLog` on failure,
  cached uniform locations, and `BuiltinShader::{Flat, Textured}` read from
  `giochi-engine-3d/shaders/*.vert|frag` with `include_str!` (R10).
- `render3d`: `create_mesh`/`destroy_mesh`, `create_builtin_shader`/`load_shader`/
  `destroy_shader`, `draw_mesh`, `draw_mesh_colored` and `release_all`.
- `examples/cube_demo.rs` draws a tumbling cube, with `--quadro` to capture a BMP and
  `--obj` to draw a model file instead — the loader is the only code here that parses
  untrusted input, so it needs a path that actually runs on a console.

### Fixed — two cube faces were wound backwards

`+X` and `-X` wound clockwise seen from outside, so with culling on the cube looked
hollow. The test that checked only the first face passed; the one that checks all six
found both. There is now a test per face, and it compares the geometric normal against
the declared one.

### Fixed — the OBJ normal pass underflowed on multi-object files

The derived-normals pass walked the whole index list instead of only the indices just
appended, so a second object subtracted a `base` larger than its own indices. Debug
builds panicked; release builds computed normals for the wrong vertices.

### Added — the VAO fallback is tested

`glGenVertexArrays` is core in GLES 3.0 only; GLES 2.0 needs
`GL_OES_vertex_array_object` or nothing. No developer machine lacks VAOs, so
`GIOCHI_FORCE_NO_VAO=1` forces the per-draw attribute path and CI runs the pipeline tests
and the example through it. Both paths light the same pixels.

### Added — CI exercises the 3D pipeline

Under `SDL_VIDEODRIVER=offscreen` (the `dummy` driver has no OpenGL): shader compilation,
a rasterised cube, the no-VAO fallback, and a frame capture whose BMP dimensions are
asserted so an all-black image cannot pass.

### Added — 3D, phase 10: maths

- `math3d::{Vec3, Quat, Mat4, Transform3D, Camera3D}`, all `#[repr(C)]`, with `glam` as
  an implementation detail that never appears in a public field.
- `Mat4` is column-major so `as_ptr()` goes straight to `glUniformMatrix4fv`. The
  constructors return `Err` for a degenerate frustum instead of producing a matrix that
  renders nothing.
- `Camera3D::aspect == 0.0` means *unresolved*, and projection fails rather than
  guessing 16:9 — on a console the panel is the truth (ADR-035).
- `RenderContext3D::begin_frame` now takes the window and sets the GL viewport from the
  **real drawable size**, exposing `drawable_size()`/`aspect()` for the camera.
- 95 tests in the crate (was 27), including 9 layout assertions that lock the documented
  struct sizes and prove no SIMD type leaked into the surface.

### Fixed — the projection used the Vulkan depth range

`glam::perspective_rh` maps depth to `0..1`; OpenGL ES expects `-1..1`. The first
version used the wrong one: every matrix looked plausible, no GL error was raised, and
geometry would only break as it approached the near plane. Caught by a test asserting
the NDC depth at the near and far planes; `math3d` now uses the `_gl` variants and
`tests/math3d_integration.rs` pins the range.

### Fixed — the viewport was never set

`begin_frame` cleared and presented without calling `glViewport`, so the viewport stayed
at whatever the driver defaulted to. On KMSDRM the drawable is the panel and not the
requested size (ADR-035), so a scene would have been drawn into a corner and clipped.

### Added — 3D, phase 9 (extension v2.1)

3D arrives as a **separate crate**, not a render backend: `giochi-engine-3d` drives
GLES through EGL while `giochi-engine` keeps `sdl2::render`. A game picks one. ADR-037
supersedes ADR-005 for the 3D half only.

- `context`: GLES context creation through SDL2 (`configure_attributes` before the
  window, because `SDL_GL_*` is process-global), `glow` loading, swap, explicit
  `GlState` applied every frame.
- `render3d`: `RenderContext3D` with `begin_frame`/`end_frame`, `take_gl_error` and
  `read_pixels` for asserting on pixels instead of on the absence of errors.
- `math3d`: `Color3D`, `#[repr(C)]`, 32 bytes, NaN-safe clamping.
- `docs/C_ABI_CONTRACT.md` part II (§8–§12): the complete 3D type set, ABI version 2
  specified, phase 14 function table declared — written before the code, per R11.
- `docs/3D.md`: driver table, troubleshooting, per-phase state.
- ADR-037 (separate crate), ADR-038 (GLES 2.0 default, 3.0 opt-in), ADR-039 (opaque
  engine pointer in the 3D ABI).
- 2D crate additions are strictly additive: `Window::new_opengl`, `Window::sdl_window`,
  `Platform::video_subsystem`. No existing signature changed.

**Validated on the PX30** (Mali-G31/Panfrost, Mesa 24.0.0): 300 frames with no GL
error at either GLES version, 1200 frames in 20.57 s (58.3 fps).

### Fixed — GLES version request ignored by SDL2/KMSDRM

Asking for a GLES 2.0 context on this driver produced `OpenGL ES 3.1` regardless.
Reporting the driver's answer made `supports_gles3()` untrustworthy: a caller that
requested the 2.0 floor could have a 3.0-only path activate. Now a 2.0 request always
reports 2.0, and a 3.0 request reports 3.0 only when the driver confirms it, otherwise
2.0 with a warning. `docs/KMSDRM.md` §8.8.

### Changed — CI runs the 3D path

`SDL_VIDEODRIVER=dummy` has no OpenGL; `offscreen` has the full EGL/GLES stack. The
smoke job runs the 3D integration tests and the example under `offscreen`, plus one run
with `GIOCHI_GL_VERSION=3` to exercise the opt-in path.

### Changed — release tooling

- `scripts/verify-release-artifact.sh` unpacks a release archive and *runs* it: layout,
  version stated by the header, exported ABI symbols, the demo, the Lua game and a C
  consumer compiled against the archive's own `include/` and `lib/` — then all three
  again with the PNGs deleted, which is the codec-less console case. `release.yml` runs
  it on the packaged x86_64 archive before attaching it, and checks the ARM64 archive's
  layout and ELF architecture, so "well-formed tarball" can no longer stand in for
  "working tarball".
- CI lints the workflow files with `actionlint` (pinned to 1.7.7). Every job there runs
  shell that `shellcheck` never sees, and a YAML mistake otherwise only shows up as a
  red X after the push that was meant to prove the change works.

## [0.1.1] - 2026-11-07

Everything here came from the first run on real console hardware. The 0.1.0 release sat
in draft precisely because these defects would have shipped in it.

### Changed — release tooling

- `scripts/check-version.sh` verifies that the version in `Cargo.toml` is echoed by
  the member pins, the Rust constants, the generated header, the docs, the changelog
  and `Cargo.lock`. It runs in `gates.sh` and in CI, so a bump cannot leave a release
  whose artefacts disagree about what they are.
- `CONTRIBUTING.md` documents the release procedure and the six files a bump touches.

### Documentation — hardware traps corrected

- §8.1 of [docs/KMSDRM.md](docs/KMSDRM.md) prescribed `chmod -x` and `kill -TERM` on
  `giochi-init`. Both were wrong and cost three failed runs:
  - BusyBox applies the umask to a symbolic mode and this image runs `umask 0077`, so
    `chmod -x` produced `-rw-r-xr-x` — still executable, and since everything runs as
    root `[ -x ]` stayed true, so the supervisor respawned the launcher mid-test. Use
    `chmod 0644` and verify.
  - `/etc/inittab` registers the supervisor as `::respawn:`, so killing it only makes
    BusyBox start a new one, and its launcher child is orphaned with DRM master still
    open. Killing the launcher once is enough; the supervisor treats SIGTERM as a
    deliberate exit and zeroes its crash quota.
  - SIGTERM to the launcher is honoured *sometimes*; its `SigCgt` includes signal 15.
    Escalate to SIGKILL after a grace period.
- §8.7 records the run that proves the BMP fallback is load-bearing on this image:
  `player.png` fails with "Unsupported image format" and `player.bmp` loads.

### Verified on real hardware

The first run on an actual console — a Rockchip PX30 handheld (Buildroot 2024.02,
kernel 6.12, aarch64, 640x480 DSI panel, glibc 2.38, no X11, no Wayland) — found four
portability bugs that neither the desktop suite nor CI could have caught. All four are
fixed; the measurements are in [docs/KMSDRM.md](docs/KMSDRM.md) §8.

### Fixed — hardware validation

- **A codec-less `libSDL2_image` killed texture loading entirely.** On this image
  `libSDL2_image` links only `libSDL2`, `libm` and `libc`: PNG and JPEG are compiled as
  "not supported" stubs. Because `IMG_Init` fails when *any* requested flag is
  unavailable, asking for `PNG | JPG` made the engine declare the whole subsystem dead —
  even though BMP, TGA, PNM and QOI need no flags and worked all along. The subsystem is
  now opened with no flags and each optional decoder is probed separately, warning once
  per missing format. ADR-034.
- **KMSDRM is fullscreen-only, and the log said otherwise.** Requesting 1280x720 on a
  640x480 panel opens 640x480 with no error and no scaling, but startup printed the
  *configured* size — the worst pairing for debugging a cropped scene. The engine now
  reports the real drawable and logs `requested WxH, backend opened WxH` when they
  differ. ADR-035.
- **The driver name is `KMSDRM`, in capitals.** `x11` and `wayland` are lower case, so
  the natural `strcmp(driver, "kmsdrm")` never matched on a console and the mistake was
  invisible on a desktop. Documented, and the C smoke test now compares case-insensitively.
- **The ARM64 sysroot cross build leaked host packages.** Two independent omissions:
  the CMake toolchain file set `CMAKE_SYSROOT` without `CMAKE_FIND_ROOT_PATH`, and
  pkg-config still answered with host x86_64 `.pc` files, so SDL2 enabled
  X11/Wayland/EGL/PulseAudio/sndio and the aarch64 linker was handed host sonames. Both
  are set now (`cmake/aarch64-linux-toolchain.cmake`, `scripts/build-aarch64.sh`).

### Added — hardware validation

- Every asset is now committed twice, as `player.png`/`player.bmp` and
  `checker.png`/`checker.bmp`, with identical pixels. On the R35S a plain checkout
  previously could not run its own demo at all. The demo, the Lua reference game and
  both ABI smoke tests fall back to the BMP when a build has no PNG decoder;
  `scripts/png-to-bmp.py` regenerates the twins (`--check` compares bytes and
  `scripts/gates.sh` runs it) and `giochi-engine/tests/asset_formats.rs` decodes both
  through SDL. ADR-036.
- `scripts/hardware-check.sh` repeats the whole hardware run — cross-build, deploy,
  release DRM master, demo, frame capture, Lua game, C consumer, restore the console —
  so validating the next unit does not need the archaeology this section documents.
- `docs/KMSDRM.md` §8 records what the run actually measured, including the two traps
  that cost the most time: a shipped console's own launcher already holds DRM master
  (so the "stop your X server" message is misleading there), and the supervisor gives up
  permanently after five crashes in a minute, leaving the screen black with no recovery
  short of signalling `giochi-init`.
- Measured on that device: 300 demo frames at 59.4 fps, a 1200-frame Lua game at
  59.5 fps with **zero live textures** afterwards, `c_smoke: OK (abi 1, engine 0.1.0)`,
  and 21.9 MB resident.

## [0.1.0] - 2026-11-07

The first release: a working 2D engine in Rust on SDL2 whose public surface is
C-shaped end to end, so a C, C++, Lua, Python, Go, Zig or C# binding is a wrapper
rather than a rewrite. Runs on `x86_64-unknown-linux-gnu` and
`aarch64-unknown-linux-gnu`; auto-selects KMSDRM on a bare Linux console and
falls back to the desktop driver elsewhere.

### Verified on the real runners

`ci.yml`, `cross-compile.yml` and `release.yml` are green on GitHub, including the
ARM64 link and the packaged `v0.1.0` draft release with both archives.

### Fixed — CI on the runner, after the workflows started working

- `ubuntu-latest` moved from 24.04 to 26.04, and the ARM64 multiarch recipe broke with
  it: `libcrypt-dev:amd64 Breaks libcrypt-dev:arm64 (!= 1:4.5.1-1)`, because the ports
  suite was hard-coded to `noble` while the host had become something newer. The recipe
  now lives in `scripts/install-arm64-deps.sh`, derives the suite from the machine's
  `/etc/os-release`, and the two jobs that need matching indexes are pinned to
  `ubuntu-24.04` rather than tracking a moving target.

### Fixed — false minimum Rust version

- `rust-version` declared **1.75**, which no combination of the pinned dependencies can
  satisfy: `mlua 0.10` requires 1.79 and `size_of` in the prelude requires 1.80. Probed
  with `cargo +1.79 build --workspace` (fails) and `cargo +1.82 build --workspace`
  (passes), so the declared floor is now **1.82** and the README says the same. Anyone on
  an older toolchain gets cargo's clear message instead of a confusing failure inside a
  dependency. `clippy.toml` carried the same stale number and is aligned. ADR-033.
- Correcting the MSRV immediately unlocked a lint that had been suppressed by the false
  1.75 floor: `read_asset_vec` used the pre-`Result::inspect` idiom (stable since 1.76).
  It is now `inspect`, so the length check reads as a check rather than a rewrite.

### Fixed — CI never passed

Every workflow run on `main` failed, from phase 6 onwards. Four causes:

- **The X11 headers were missing.** SDL2's bundled CMake configure enables the X11
  video backend whenever it can see any X11 library, then requires `Xext.h` and the
  rest. The apt list never installed them; the build worked locally only because a
  desktop dev machine has them.
- **The host SDL2 satellites were missing.** `bundled` builds core SDL2 only, so
  linking the `cdylib` failed with `cannot find -lSDL2_mixer`. This was already
  documented for ARM64 and had never been tested on x86_64.
- **The package list was duplicated across four jobs**, which is how both omissions
  survived. Replaced by `scripts/install-deps.sh`, a single list.
- **Three workflows had been replaced by cut-down versions**, and the `git add -A`
  commits of phases 7 and 8 swept them in: `ci.yml` without the `ffi`, `smoke` and
  cross-check jobs, `cross-compile.yml` with a single job, `release.yml` ARM64-only.
  Restored to what the documentation describes.

- `tests/api_guide.rs` asserted that `play_sound(0, 0)` returns `INVALID_HANDLE`, but a
  machine without a sound card returns `AUDIO` (ADR-021). It passed on a desktop and
  would have failed on every runner; it now accepts both documented codes.

Verified by mirroring the entire CI matrix in a clean `ubuntu:24.04` container: 16/16
steps pass (fmt, clippy, build, 209 tests, doc, header, C and Python FFI, demo, five
examples, `mini_game.lua`).

### Added — post-release audit

- `giochi-engine/tests/c_shape.rs`: the C-shaped rules (R1, R3) are now checked
  mechanically over the whole crate source and run as part of `cargo test` — every
  public type `#[repr(C)]`, every `#[repr(C)]` struct ending in `_reserved: [u32; N ≥ 4]`,
  no public field holding `Rc`/`Arc`/`Box`/`String`/`Vec`/`HashMap`, and no public
  function with generic parameters or an explicit lifetime. The one deliberate
  exception (`GiochiError`, required by R4) is an allow-list entry that must cite the
  rule that allows it. ADR-032.

### Fixed — post-release audit

- `FrameClock` was public without `#[repr(C)]` **and** without `_reserved`, violating
  R1 and R3; `SceneManager` had `_reserved` but no `#[repr(C)]`, violating R1. Both are
  `#[repr(C)]` now, and `FrameClock` gained its reserved tail.
- `giochi-engine/src/lib.rs` still announced that unimplemented functions panic with
  `todo!("fase N")`, which stopped being true at phase 5.
- `assets/manager.rs` and `render/texture.rs` referred to work "landing in phase 7" and
  "the ResourceManager's job in phase 4"; both now describe the finished behaviour.

### Added — phase 8 (Lua binding)

- **`giochi-engine-lua`** is a working binding, not a stub: a `giochi` module for Lua
  5.4 (mLua, vendored) with `giochi.app`, the frame callbacks, textures, sounds, music,
  input, drawing, the camera and named key/mouse/axis/button tables. The crate is
  `#![forbid(unsafe_code)]`, like the core.
- **Capabilities instead of a global engine** (ADR-030): `update(time, input, audio)`
  and `render(gfx)` receive exactly what the engine lends them, and the values stop
  working when the callback returns, so a script cannot outlive its borrow. The
  texture registry is `Rc`-shared, which is why `Texture` can free itself.
- **`Texture` freed by `Drop` *and* by `:destroy()`** (ADR-031); `Sound`/`Music` are
  app-scoped because the mixer belongs to the engine. Both rules are documented and
  asserted — `app:texture_count() == 0` at the end of the reference game.
- **Errors end the run**: a Lua error inside a callback stops the loop and is
  re-raised by `app:run`, so a broken script never leaves a window on screen.
- `giochi-demo lua <script> [args...]`, with `arg[0]`/`arg[1..]` per Lua convention.
- `giochi-engine-lua/examples/mini_game.lua`: a complete space shooter (movement,
  shooting, drones, collisions, lives, game over, synthesised beep) in ~250 lines,
  with `--auto`, `--frames` and test-only `--lives`/`--ram`/`--spawn`/`--speed` flags.
  It returns a summary table so tests assert on the outcome instead of parsing stdout.
- `docs/LUA_BINDING.md`: the module reference, the capability table, handle lifetimes,
  design notes and the test matrix.
- `tests/lua_smoke.rs` and `tests/mini_game_script.rs`; a Lua smoke run in CI and in
  the release workflow, which now ships `lua/mini_game.lua` with the binary.

### Added — phase 7 (C ABI)

- **`libgiochi`**: `giochi-engine-capi` is now a real `cdylib` + `staticlib` exposing
  54 functions — lifecycle, statistics, textures, drawing, camera, keyboard, mouse,
  gamepad, sound, music, asset reading and scene callbacks. Every fallible call
  returns an `int32_t` code; handles are opaque `uint64_t` where `0` is never valid.
- **`giochi.h`**, generated by `cbindgen` from the Rust crate and never edited by
  hand. `scripts/gen-header.sh --check` fails when the committed copy is stale.
- **Thread-local error slot** with `giochi_get_last_error()`, cleared on entry to
  every call so a successful call always leaves it empty.
- **Panic guard** on every export: an unwind becomes `GIOCHI_ERROR_INTERNAL` with
  its message instead of undefined behaviour. Calls before `giochi_engine_init` or
  from another thread report `GIOCHI_ERROR_NOT_INITIALIZED` instead of racing.
- **C scenes** as a callback table (`GiochiSceneCallbacks`) plus `user_data`.
  `giochi_engine_run_scene` brackets exactly one `on_enter`/`on_exit` pair and leaves
  the stack empty, so the same handle can be run again.
- `giochi_engine_step(frame_time)` for hosts that own the pacing, plus
  `giochi_engine_frames`/`steps`/`elapsed`/`timestep` statistics and
  `giochi_engine_video_driver`.
- `giochi_texture_create_memory` decodes an encoded image from memory, for targets
  without a filesystem.
- `scripts/ffi-smoke.sh`: builds `libgiochi`, compiles `tests/c_smoke.c` with
  `-Wall -Wextra -Werror` against the generated header, runs it, then runs
  `tests/python_smoke.py`. Both are real consumers; both run in CI.
- `docs/C_ABI.md`: the practical guide to consuming the ABI, including the
  "which subsystem may a callback use" table and a section per target language.
- CI job `ffi`, and a header check in the `gates` job.

### Changed — phase 7

- `giochi_texture_destroy`, `giochi_sound_destroy`, `giochi_music_destroy` and
  `giochi_scene_destroy` return `int32_t` instead of `void`: a double destroy is an
  error the contract already required to be *reported*, and a `void` function cannot
  report it.
- `giochi-engine-capi`'s library target is named `giochi`, so the artefacts are
  `libgiochi.so` / `libgiochi.a` as documented, and Rust consumers `use giochi::*`.
- `RenderContext` stores its `TextureRegistry` behind `Rc` and exposes
  `shared_textures()`, so the C ABI can create and destroy textures from inside a
  callback without borrowing the engine (ADR-028).
- `Engine::step(frame_time)` added; `run_current` and `step` now share one
  implementation of the frame body (ADR-029).

### Added — phase 6 (polish)

- `docs/ARCHITECTURE.md`: layer diagram, the dependency rules that keep the crates
  acyclic, ownership and lifetime rules, the mandated per-frame order, a table of
  the mechanisms that enforce the C-shaped surface, the failure policy and the
  testing strategy.
- `docs/KMSDRM.md`: how the driver is negotiated, environment hints, the
  `/dev/dri` permission problem and how to fix it, a table of the typical failure
  messages, the runtime libraries needed on the target and a verification recipe.
- `docs/API_GUIDE.md`: task-oriented guide covering the five-minute example,
  configuration, scenes and transitions, inspecting a running loop, screen-space
  versus world-space drawing, the input edge semantics, audio and silent mode,
  assets, math, the complete error-code table, and recommended game patterns.
- `giochi-engine/tests/api_guide.rs`: compiles and executes every example in
  `API_GUIDE.md`, so the guide cannot drift from the code.
- GitHub Actions: `ci.yml` (fmt, clippy `-D warnings`, build, test, doc on x86_64;
  ARM64 cross-check; demo and example smoke runs), `cross-compile.yml` (dedicated
  ARM64 build that inspects the produced binaries) and `release.yml` (tagged
  x86_64 and aarch64 archives attached to a draft GitHub release).
- Repository housekeeping: issue templates, a pull-request template and Dependabot
  configuration.
- `scripts/build-aarch64.sh`: a full ARM64 cross **build** (not just `cargo check`)
  that resolves the SDL2 satellite libraries from `CROSS_SYSROOT` or the
  Debian/Ubuntu multiarch directory, fails with actionable instructions when they
  are absent, and asserts the produced binaries are AArch64 ELF. Run by
  `cross-compile.yml` and `release.yml`.
- `docs/CROSS_COMPILE.md` rewritten: the two scripts and what each one proves, the
  verified multiarch recipe, console sysroots, the linker requirement and the
  satellite-library requirement.
- `README.md` rewritten for 0.1.0: badges, prerequisites, native and cross builds,
  the KMSDRM driver switch, the examples, and links to every guide.

### Fixed — phase 6

- **The primary target could not be built.** `cargo check` never links, so the
  per-phase gate was green while `aarch64-unknown-linux-gnu` failed to produce a
  single binary. Two causes, both fixed: `.cargo/config.toml` had no
  `[target.aarch64-unknown-linux-gnu] linker`, so Cargo handed ARM64 objects to the
  host `cc` (`rust-lld: --fix-cortex-a53-843419 is only supported on AArch64`); and
  nothing provided the ARM64 `libSDL2_image`/`libSDL2_mixer`/`libSDL2_ttf` that the
  `image`/`mixer`/`ttf` features link against, because `bundled` builds core SDL2
  only. Verified end to end in a clean `ubuntu:24.04` container, which now produces
  an `ELF 64-bit LSB pie executable, ARM aarch64`. See ADR-027.
- `docs/CROSS_COMPILE.md` claimed `scripts/check-aarch64.sh --release` performed a
  full compile and link. It never did — `--release` was forwarded to `cargo check`.

### Added — phase 5

- Phase 5 — scenes and the `Engine` facade: `trait Scene` with
  `on_enter`/`on_exit`/`update`/`render`/`transition`, `SceneManager` with
  `push`/`pop`/`replace`/`clear` (calling `on_enter`/`on_exit` exactly once per
  scene), and `Engine`, which owns the platform, renderer, audio, input and scene
  stack and drives them through the fixed-timestep loop.
- `Engine::run`, `run_current`, `push_scene`/`replace_scene`/`pop_scene`,
  `set_frame_limit`, `reset_quit`, `run_stats` and a `Drop` that releases scenes,
  audio, cached resources and textures in dependency order.
- `SceneTransition` (`Continue`/`Quit`/`Replace`/`Push`/`Pop`) applied by the engine
  **after** the frame is presented, so a scene is never freed mid-render, plus a
  runaway guard that reports a scene transitioning every frame.
- `RunStats` (`frames`, `steps`, `elapsed`) with derived `fps`, `step_rate` and
  `frame_time_ms`.
- `giochi-demo` rebuilt on `Engine` + `Scene`: movable sprite, bouncing companion,
  beep, background grid and `--verify` for one-frame pipeline checks.
- Example `mini_game`: a complete space shooter (movement, shooting, collision,
  lives, score, progressive difficulty, game over, procedurally generated shot
  sound) using every module, with `--frames` and `--auto`.
- `tests/engine_smoke.rs`: headless integration test of the loop, the scene stack
  lifecycle and the transition paths.

### Changed — phase 5

- `Scene::update` now receives `&mut AudioSystem` in addition to `Time` and
  `&Input` (ADR-024). Scenes had no legal way to play a sound they had loaded.

### Fixed — phase 5

- `SceneTransition::Quit` broke out of the loop without stopping it, leaving
  `Engine::is_running()` true; it now requests a quit so the state is coherent.

### Added — phase 4

- Phase 4 — assets and audio: `asset_size`/`read_asset` reading into a
  caller-owned buffer (never truncating, 64 MiB cap) and `ResourceManager`, a
  path-keyed texture cache where loading the same path twice performs **one**
  upload. `RenderContext` gains `load_texture`, `cached_texture`,
  `clear_resource_cache` and access to the cache.
- `AudioSystem` on top of SDL_mixer: sound effects and streamed music behind
  opaque `SoundHandle`/`MusicHandle`, with `play_sound`, `play_music`,
  `pause_music`, `resume_music`, `stop_music`, master volume clamped to `0..=128`
  and `music_state`.
- A machine without an audio device now runs in **silent mode**: loading and
  playing return `GIOCHI_ERROR_AUDIO` while the engine keeps running (ADR-021).
  `AudioSystem::silent()` makes that path testable without a sound card.
- Example `audio_test`: synthesises a 16-bit stereo WAV at runtime (no committed
  binary asset), plays it on `Space`, adjusts volume with the arrow keys, mutes
  with `M`, and supports `--beep`/`--frames` for scripted verification.
- `tests/assets_audio_smoke.rs`: headless coverage of the loader, the cache
  (two loads → one texture, stale-handle reload, cache clear) and the sound
  lifecycle on a real device.

### Added — phase 3

- Phase 3 — input: `KeyboardState`, `MouseState` and `GamepadState` aggregated by
  `Input`, which snapshots one consistent frame view via `Input::update(&[Event])`
  (called before the scene's update). Keyboard and mouse expose down/pressed/
  released queries; the mouse also reports position, per-frame delta and wheel.
- A key pressed **and** released between two frames reports both edges, so a fast
  tap is never lost; SDL key auto-repeat does not re-trigger `pressed`.
- Gamepad support: the lowest-indexed device SDL maps as a game controller is
  player one, with live axis/button queries normalised and clamped to `[-1.0, 1.0]`
  and device add/remove handling. A missing controller subsystem degrades to a
  warning instead of an error.
- `Input::without_gamepad()`, `apply_event`, `begin_frame` and
  `keyboard_mut()`/`mouse_mut()` so tests, replays and the future C ABI can inject
  input through the same state machines.
- Example `input_test`: WASD/arrows move, `Space` cycles the colour, the right
  button drags the square, clicks leave fading markers, the wheel resizes it and a
  gamepad's stick/D-pad also moves it.
- `tests/input_smoke.rs`: headless end-to-end input test injecting real SDL events
  through `Platform::push_event`.

### Fixed — phase 3

- The mouse delta was double-counted by adding both the position difference and
  SDL's `xrel`/`yrel`; the engine now uses SDL's relative motion only.

### Added — phase 2

- Phase 2 — 2D rendering: `RenderContext` (owns the SDL canvas, the texture
  registry and the current camera), `clear`/`draw_rect`/`draw_texture`/
  `draw_sprite`/`present`, a float-rect → `SDL_Rect` conversion that rounds and
  clamps instead of wrapping, and `read_pixels` for screenshot tooling.
- `TextureRegistry`: opaque `u64` texture handles backed by `HandleRegistry`,
  `create_texture(path)`, `create_texture_from_rgba`, `destroy_texture`,
  `dimensions`/`size`, `contains`, `len`, and a `Drop` that frees everything.
- `Camera::world_to_screen`, `screen_to_world` (exact inverse),
  `world_rect_to_screen` and `viewport_center`, with `zoom` sanitised to `1.0` for
  non-finite/non-positive values.
- `Sprite::world_rect`, `translate` and `is_drawable`; `Vec2` operators
  (`Add`/`Sub`/`Mul<f32>`) plus `length`/`distance`/`is_finite`; `Rect`
  `intersection`/`contains`/`center`.
- Examples `hello_rect` and `moving_sprite`, with `--frames N` for smoke runs, and
  `assets/player.png`/`assets/checker.png`.
- `tests/render_smoke.rs`: headless renderer test that verifies drawn pixels via
  `read_pixels`, invalid-handle and missing-asset errors, and that the live texture
  count returns to zero.

### Changed — phase 2

- `sdl2` is built with the `unsafe_textures` feature so textures can live in an
  opaque handle registry without a public lifetime (ADR-017). `RenderContext` now
  consumes the `Window` and owns it (ADR-018).

### Added — phase 1

- Phase 1 — platform and game loop: `Platform` (SDL2 video/timer/events with a
  shared `Rc` context), `Window` (fullscreen desktop, size, drawable size, title,
  fullscreen query), `Time::advance` with NaN/negative sanitisation, `FrameClock`,
  and `GameLoop` with a 1/60 s fixed timestep, a 0.25 s catch-up clamp and
  `QuitSignal` handling for `Escape`/window close.
- KMSDRM driver negotiation: `kmsdrm` is selected only when `SDL_VIDEODRIVER` is
  unset, with a logged fallback to the desktop driver, and a descriptive
  `/dev/dri` diagnostic when KMSDRM fails for an explicitly selected driver
  (ADR-015).
- `giochi-demo` now opens a 1280x720 window that closes on `Escape` or window
  close, with a `--frames N` flag for deterministic runs.
- `tests/platform_smoke.rs`: headless (dummy driver) integration test covering
  platform init, window creation, argument validation and the full
  Escape → `QuitSignal` → loop-stopped path.

### Fixed — phase 1

- A fixed timestep coarser than `MAX_FRAME_TIME` could never advance the
  simulation; the frame clamp is now `max(MAX_FRAME_TIME, fixed_timestep)`.
- The demo's frame limiter subtracted the *whole previous frame period* from the
  budget, so sleep and work were both charged to the same target and the loop
  settled at half the intended rate (~8 ms instead of 16.6 ms per frame). Sleeping
  is now derived from the current iteration's work time, via
  `GameLoop::sleep_ms`.

### Added — phase 0

- Phase 0 — bootstrap: four-crate workspace (`giochi-engine`,
  `giochi-engine-capi`, `giochi-engine-lua`, `giochi-demo`), C-shaped value types
  (`Vec2`, `Rect`, `Color`, `Sprite`, `Camera`, `Time`, `EngineConfig`,
  `WindowConfig`), crate-private `HandleRegistry<T>`, `GiochiError` with the
  numeric code table, and stub signatures for every module of phases 1–8.
- `docs/C_ABI_CONTRACT.md`: authoritative C ABI v1 specification, including
  projected struct layouts, error codes and the full function table.
- `docs/DECISIONS.md`: sixteen ADRs covering the workspace split, handles,
  error model, Lua binding, 2D-only scope and the ABI layout rules.
- `docs/CROSS_COMPILE.md`, `scripts/gates.sh`, `scripts/check-aarch64.sh` and the
  ARM64 CMake toolchain file that makes the bundled SDL2 build cross-compile.
- `giochi-engine/tests/abi_layout.rs`: byte-size and alignment assertions for
  every `#[repr(C)]` type in the contract.

[Unreleased]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/compare/v0.5.1...main
[0.5.1]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.5.1
[0.5.0]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.5.0
[0.4.0]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.4.0
[0.3.1]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.3.1
[0.3.0]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.3.0
[0.2.2]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.2.2
[0.2.1]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.2.1
[0.2.0]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.2.0
[0.1.1]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.1.1
[0.1.0]: https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/tag/v0.1.0
