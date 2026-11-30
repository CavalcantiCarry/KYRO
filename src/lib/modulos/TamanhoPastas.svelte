<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    type Alvo,
    type ArquivoGrande,
    type FilhoPasta,
    type ResumoVarredura,
    type Unidade,
    type VistaPasta,
  } from "$lib/api";
  import { tarefas } from "$lib/tarefas.svelte";
  import { bytes, data, numero, percentual } from "$lib/formato";
  import { tp } from "./estadoTamanhoPastas.svelte";
  import MenuContexto, { type EntradaMenu } from "$lib/componentes/MenuContexto.svelte";
  import Confirmar from "$lib/componentes/Confirmar.svelte";

  type Aba = "pastas" | "maiores" | "opcoes";
  type ChavePasta = "nome" | "tamanho" | "arquivos" | "pastas" | "modificado";
  type ChaveArquivo = "nome" | "caminho" | "tamanho" | "modificado";

  /** Linha exibida (pasta da árvore ou arquivo da lista de maiores). */
  interface Linha {
    chave: string;
    nome: string;
    caminho: string;
    tamanho: number;
    em_disco: number;
    modificado_ms: number;
    alvo: Alvo;
    pasta?: FilhoPasta;
  }

  let unidades = $state<Unidade[]>([]);
  let raiz = $state("");
  let erro = $state<string | null>(null);
  let aviso = $state<string | null>(null);

  let resumo = $state<ResumoVarredura | null>(null);
  let vista = $state<VistaPasta | null>(null);
  let maiores = $state<ArquivoGrande[]>([]);
  let aba = $state<Aba>("pastas");
  let emDisco = $state(false);

  let ordemPastas = $state<{ chave: ChavePasta; desc: boolean }>({ chave: "tamanho", desc: true });
  let ordemArquivos = $state<{ chave: ChaveArquivo; desc: boolean }>({ chave: "tamanho", desc: true });

  let selecao = $state<Set<string>>(new Set());
  let ancora = $state<number | null>(null);
  let menu = $state<{ x: number; y: number } | null>(null);
  let confirmacao = $state<{ permanente: boolean; linhas: Linha[] } | null>(null);
  let tabela = $state<HTMLElement>();

  const ativa = $derived(tp.ativa);
  const tarefa = $derived(ativa ? tarefas.buscar(ativa.id) : undefined);
  const varrendo = $derived(tarefa?.estado === "rodando" || tarefa?.estado === "pausada");
  const tam = (x: { tamanho: number; em_disco: number }) => (emDisco ? x.em_disco : x.tamanho);

  // ---------- linhas e ordenação ----------
  const linhasPastas = $derived.by<Linha[]>(() => {
    if (!vista) return [];
    const ls = vista.filhos.map((f) => ({
      chave: `p:${f.indice}`,
      nome: f.nome,
      caminho: f.caminho,
      tamanho: f.tamanho,
      em_disco: f.em_disco,
      modificado_ms: f.modificado_ms,
      alvo: { tipo: "pasta" as const, indices: [...(ativa?.trilha.map((t) => t.indice) ?? []), f.indice] },
      pasta: f,
    }));
    const { chave, desc } = ordemPastas;
    const valor = (l: Linha): number | string => {
      switch (chave) {
        case "nome":
          return l.nome.toLowerCase();
        case "tamanho":
          return tam(l);
        case "arquivos":
          return l.pasta!.arquivos;
        case "pastas":
          return l.pasta!.pastas;
        case "modificado":
          return l.modificado_ms;
      }
    };
    return ordenar(ls, valor, desc);
  });

  const linhasArquivos = $derived.by<Linha[]>(() => {
    const ls = maiores.map((a) => ({
      chave: `a:${a.caminho}`,
      nome: a.caminho.slice(a.caminho.lastIndexOf("\\") + 1),
      caminho: a.caminho,
      tamanho: a.tamanho,
      em_disco: a.em_disco,
      modificado_ms: a.modificado_ms,
      alvo: { tipo: "arquivo" as const, caminho: a.caminho },
    }));
    const { chave, desc } = ordemArquivos;
    const valor = (l: Linha): number | string => {
      switch (chave) {
        case "nome":
          return l.nome.toLowerCase();
        case "caminho":
          return l.caminho.toLowerCase();
        case "tamanho":
          return tam(l);
        case "modificado":
          return l.modificado_ms;
      }
    };
    return ordenar(ls, valor, desc);
  });

  const linhas = $derived(aba === "maiores" ? linhasArquivos : linhasPastas);
  const selecionadas = $derived(linhas.filter((l) => selecao.has(l.chave)));

  function ordenar(ls: Linha[], valor: (l: Linha) => number | string, desc: boolean) {
    return ls.sort((a, b) => {
      const va = valor(a);
      const vb = valor(b);
      const c = typeof va === "string" ? va.localeCompare(vb as string, "pt-BR", { numeric: true }) : va - (vb as number);
      return desc ? -c : c;
    });
  }

  function ordenarPor(chave: ChavePasta | ChaveArquivo) {
    if (aba === "maiores") {
      const k = chave as ChaveArquivo;
      ordemArquivos = { chave: k, desc: ordemArquivos.chave === k ? !ordemArquivos.desc : k !== "nome" && k !== "caminho" };
    } else {
      const k = chave as ChavePasta;
      ordemPastas = { chave: k, desc: ordemPastas.chave === k ? !ordemPastas.desc : k !== "nome" };
    }
  }

  function seta(chave: string) {
    const o = aba === "maiores" ? ordemArquivos : ordemPastas;
    return o.chave === chave ? (o.desc ? " ▼" : " ▲") : "";
  }

  function ariaSort(chave: string): "ascending" | "descending" | "none" {
    const o = aba === "maiores" ? ordemArquivos : ordemPastas;
    return o.chave === chave ? (o.desc ? "descending" : "ascending") : "none";
  }

  // ---------- carregamento ----------
  onMount(async () => {
    await tp.carregarOpcoes();
    emDisco = tp.opcoes.emDiscoPadrao;
    unidades = await api.unidadesListar();
    raiz = (await api.configObter<string>("tamanho_pastas.raiz")) ?? unidades[0]?.raiz ?? "C:\\";
  });

  // Recarrega quando muda a análise ativa ou quando a tarefa dela termina.
  const chaveCarga = $derived(`${tp.ativaId}:${tarefa?.estado ?? "-"}`);
  $effect(() => {
    void chaveCarga;
    untrack(() => carregarAnalise());
  });

  async function carregarAnalise() {
    resumo = null;
    vista = null;
    maiores = [];
    limparSelecao();
    erro = null;
    const a = tp.ativa;
    if (!a || varrendo) return;
    const r = await api.tpResumo(a.id);
    if (a.id !== tp.ativaId) return;
    if (!r) {
      if (tarefa?.estado === "erro") erro = tarefa.mensagem;
      else if (tarefa?.estado === "cancelada") erro = "Análise cancelada.";
      else erro = "Esta análise não está mais disponível.";
      return;
    }
    resumo = r;
    await Promise.all([carregarVista(), recarregarMaiores()]);
  }

  async function carregarVista() {
    const a = tp.ativa;
    if (!a) return;
    try {
      vista = await api.tpPasta(a.id, a.trilha.map((t) => t.indice));
    } catch {
      // A pasta pode ter sido removida: volta para a raiz.
      a.trilha = [];
      vista = await api.tpPasta(a.id, []);
    }
  }

  async function recarregarMaiores() {
    if (tp.ativa) maiores = await api.tpMaiores(tp.ativa.id);
  }

  // ---------- ações principais ----------
  function rotuloDe(r: string) {
    const u = unidades.find((u) => u.raiz.toLowerCase() === r.toLowerCase().replace(/\\?$/, "\\"));
    return u ? u.nome : r;
  }

  async function escolherPasta() {
    const p = await open({ directory: true, multiple: false, defaultPath: raiz || undefined });
    if (typeof p === "string") raiz = p;
  }

  async function analisar(alvo = raiz) {
    erro = null;
    aviso = null;
    if (!alvo.trim()) return;
    try {
      api.configDefinir("tamanho_pastas.raiz", alvo);
      const id = await api.tpIniciar(alvo, tp.opcoes.maxMaiores);
      const rotulo = rotuloDe(alvo);
      tp.adicionar(id, alvo, rotulo);
      tarefas.registrar(id, `Tamanho de ${rotulo}`);
      aba = "pastas";
    } catch (e) {
      erro = String(e);
    }
  }

  function entrar(indice: number, nome: string) {
    if (!tp.ativa) return;
    tp.ativa.trilha.push({ indice, nome });
    limparSelecao();
    carregarVista();
  }

  function voltarPara(nivel: number) {
    if (!tp.ativa) return;
    tp.ativa.trilha = tp.ativa.trilha.slice(0, nivel);
    limparSelecao();
    carregarVista();
  }

  // ---------- seleção ----------
  function limparSelecao() {
    selecao = new Set();
    ancora = null;
  }

  function clicarLinha(e: MouseEvent, i: number) {
    const chave = linhas[i].chave;
    if (e.shiftKey && ancora !== null) {
      const [a, b] = [Math.min(ancora, i), Math.max(ancora, i)];
      const s = e.ctrlKey ? new Set(selecao) : new Set<string>();
      for (let k = a; k <= b; k++) s.add(linhas[k].chave);
      selecao = s;
    } else if (e.ctrlKey) {
      const s = new Set(selecao);
      if (s.has(chave)) s.delete(chave);
      else s.add(chave);
      selecao = s;
      ancora = i;
    } else {
      selecao = new Set([chave]);
      ancora = i;
    }
  }

  function abrirMenu(e: MouseEvent, i: number) {
    e.preventDefault();
    if (!selecao.has(linhas[i].chave)) {
      selecao = new Set([linhas[i].chave]);
      ancora = i;
    }
    menu = { x: e.clientX, y: e.clientY };
  }

  function duploClique(l: Linha) {
    if (l.pasta && !l.pasta.link && l.pasta.estado !== "sem-acesso" && l.pasta.tem_filhos) {
      entrar(l.pasta.indice, l.nome);
    } else {
      api.shellAbrir(l.caminho).catch((e) => (erro = String(e)));
    }
  }

  // ---------- ações sobre a seleção ----------
  async function copiar(texto: string) {
    try {
      await navigator.clipboard.writeText(texto);
      aviso = "Copiado para a área de transferência.";
    } catch (e) {
      erro = `Não foi possível copiar: ${e}`;
    }
  }

  function totalSel(ls: Linha[]) {
    return ls.reduce((s, l) => s + tam(l), 0);
  }

  function pedirExclusao(permanente: boolean) {
    const ls = selecionadas;
    if (!ls.length) return;
    if (permanente && !tp.opcoes.permitirPermanente) return;
    if (!permanente && !tp.opcoes.confirmarLixeira) {
      executarExclusao(false, ls);
      return;
    }
    confirmacao = { permanente, linhas: ls };
  }

  async function executarExclusao(permanente: boolean, ls: Linha[]) {
    confirmacao = null;
    if (!tp.ativa) return;
    try {
      const r = await api.tpExcluir(tp.ativa.id, ls.map((l) => $state.snapshot(l.alvo) as Alvo), permanente);
      await aposAlteracao();
      aviso = `${r.ok} item(ns) ${permanente ? "excluído(s) permanentemente" : "enviado(s) para a Lixeira"}.`;
      if (r.erros.length) erro = r.erros.join("\n");
    } catch (e) {
      erro = String(e);
    }
  }

  async function removerDaLista() {
    if (!tp.ativa || !selecionadas.length) return;
    const r = await api.tpRemoverDaLista(tp.ativa.id, selecionadas.map((l) => $state.snapshot(l.alvo) as Alvo));
    await aposAlteracao();
    aviso = `${r.ok} item(ns) removido(s) da lista (nada foi apagado do disco).`;
  }

  async function aposAlteracao() {
    limparSelecao();
    if (!tp.ativa) return;
    resumo = await api.tpResumo(tp.ativa.id);
    await Promise.all([carregarVista(), recarregarMaiores()]);
  }

  function revelar(caminho: string) {
    revealItemInDir(caminho).catch((e) => (erro = String(e)));
  }

  const itensMenu = $derived.by<EntradaMenu[]>(() => {
    const ls = selecionadas;
    const um = ls.length === 1 ? ls[0] : null;
    const navegavel = um?.pasta && !um.pasta.link && um.pasta.estado !== "sem-acesso" && um.pasta.tem_filhos;
    const itens: EntradaMenu[] = [];
    if (um?.pasta && navegavel) itens.push({ rotulo: "Entrar na pasta", atalho: "Enter", acao: () => entrar(um.pasta!.indice, um.nome) });
    itens.push(
      { rotulo: um?.pasta ? "Abrir no Explorer" : "Abrir", desativado: !um, acao: () => um && api.shellAbrir(um.caminho).catch((e) => (erro = String(e))) },
      { rotulo: "Mostrar no Explorer", desativado: !um, acao: () => um && revelar(um.caminho) },
      "separador",
      { rotulo: ls.length > 1 ? `Copiar ${ls.length} caminhos` : "Copiar caminho", atalho: "Ctrl+C", acao: () => copiar(ls.map((l) => l.caminho).join("\r\n")) },
      { rotulo: ls.length > 1 ? "Copiar nomes" : "Copiar nome", acao: () => copiar(ls.map((l) => l.nome).join("\r\n")) },
      { rotulo: "Propriedades", desativado: !um, acao: () => um && api.shellPropriedades(um.caminho).catch((e) => (erro = String(e))) },
      "separador",
      { rotulo: "Remover da lista", acao: removerDaLista },
      { rotulo: "Enviar para a Lixeira…", atalho: "Del", perigo: true, acao: () => pedirExclusao(false) },
    );
    if (tp.opcoes.permitirPermanente) {
      itens.push({ rotulo: "Excluir permanentemente…", atalho: "Shift+Del", perigo: true, acao: () => pedirExclusao(true) });
    }
    return itens;
  });

  function teclado(e: KeyboardEvent) {
    if (menu || confirmacao) return;
    if (e.key === "a" && e.ctrlKey) {
      e.preventDefault();
      selecao = new Set(linhas.map((l) => l.chave));
    } else if (e.key === "c" && e.ctrlKey && selecionadas.length) {
      e.preventDefault();
      copiar(selecionadas.map((l) => l.caminho).join("\r\n"));
    } else if (e.key === "Delete" && selecionadas.length) {
      e.preventDefault();
      pedirExclusao(e.shiftKey);
    } else if (e.key === "Enter" && selecionadas.length === 1) {
      e.preventDefault();
      duploClique(selecionadas[0]);
    } else if (e.key === "Backspace" && aba === "pastas" && tp.ativa?.trilha.length) {
      e.preventDefault();
      voltarPara(tp.ativa.trilha.length - 1);
    } else if (e.key === "Escape") {
      limparSelecao();
    } else if (e.key === "ContextMenu" && selecionadas.length) {
      e.preventDefault();
      const r = tabela?.getBoundingClientRect();
      menu = { x: (r?.left ?? 0) + 40, y: (r?.top ?? 0) + 40 };
    }
  }

  function mudarOpcao() {
    tp.salvarOpcoes();
  }

  function usoPct(u: Unidade) {
    return percentual(u.total - u.livre, u.total);
  }
</script>

<!-- ===== Nova análise ===== -->
<div class="unidades" role="group" aria-label="Unidades">
  {#each unidades as u (u.raiz)}
    <button class="unidade" class:ativo={raiz === u.raiz} onclick={() => (raiz = u.raiz)} ondblclick={() => analisar(u.raiz)} title="Duplo clique para analisar">
      <span class="u-nome">{u.tipo === "rede" ? "🌐" : u.tipo === "removivel" ? "💾" : "🖴"} {u.nome}</span>
      <span class="u-barra" aria-hidden="true"><span style:width="{usoPct(u)}%" class:cheio={usoPct(u) > 90}></span></span>
      <span class="u-livre">{bytes(u.livre)} livres de {bytes(u.total)}</span>
    </button>
  {/each}
</div>

<div class="barra">
  <input class="caminho" bind:value={raiz} placeholder="C:\pasta" aria-label="Pasta a analisar" onkeydown={(e) => e.key === "Enter" && analisar()} />
  <button onclick={escolherPasta}>Escolher…</button>
  <button class="primario" onclick={() => analisar()} disabled={!raiz}>Analisar</button>
</div>

{#if erro}
  <p class="erro" role="alert">{erro} <button class="link" onclick={() => (erro = null)}>fechar</button></p>
{/if}
{#if aviso}
  <p class="aviso-ok" role="status">{aviso} <button class="link" onclick={() => (aviso = null)}>fechar</button></p>
{/if}

<!-- ===== Análises abertas ===== -->
{#if tp.analises.length}
  <div class="analises" role="tablist" aria-label="Análises">
    {#each tp.analises as a (a.id)}
      {@const t = tarefas.buscar(a.id)}
      <div class="chip" class:ativo={a.id === tp.ativaId}>
        <button role="tab" aria-selected={a.id === tp.ativaId} onclick={() => (tp.ativaId = a.id)}>
          {a.rotulo}
          {#if t?.estado === "rodando" || t?.estado === "pausada"}<small>analisando…</small>{/if}
        </button>
        <button class="x" aria-label="Fechar análise de {a.rotulo}" title="Fechar análise" onclick={() => tp.fechar(a.id)}>×</button>
      </div>
    {/each}
  </div>
{/if}

{#if ativa && varrendo && tarefa}
  <p class="status">{tarefa.mensagem}</p>
{/if}

{#if ativa && resumo && vista}
  <div class="resumo">
    <div><span>Total</span><strong>{bytes(resumo.tamanho)}</strong></div>
    <div><span>Em disco</span><strong>{bytes(resumo.em_disco)}</strong></div>
    <div><span>Arquivos</span><strong>{numero(resumo.arquivos)}</strong></div>
    <div><span>Pastas</span><strong>{numero(resumo.pastas)}</strong></div>
    <div><span>Tempo</span><strong>{resumo.segundos.toLocaleString("pt-BR", { maximumFractionDigits: 1 })} s</strong></div>
    {#if resumo.sem_acesso > 0}
      <div class="alerta"><span>Sem acesso</span><strong>{numero(resumo.sem_acesso)}</strong></div>
    {/if}
    <button class="reanalisar" onclick={() => analisar(ativa.raiz)}>↻ Analisar de novo</button>
  </div>
{/if}

{#if ativa || tp.analises.length === 0}
  <div class="abas" role="tablist">
    {#if ativa && resumo}
      <button role="tab" aria-selected={aba === "pastas"} class:ativo={aba === "pastas"} onclick={() => { aba = "pastas"; limparSelecao(); }}>Pastas</button>
      {#if maiores.length}
        <button role="tab" aria-selected={aba === "maiores"} class:ativo={aba === "maiores"} onclick={() => { aba = "maiores"; limparSelecao(); }}>Maiores arquivos</button>
      {/if}
    {/if}
    <button role="tab" aria-selected={aba === "opcoes"} class:ativo={aba === "opcoes"} onclick={() => (aba = "opcoes")}>⚙ Opções</button>
    {#if aba !== "opcoes" && resumo}
      <label class="opcao direita"><input type="checkbox" bind:checked={emDisco} /> Tamanho em disco</label>
    {/if}
  </div>
{/if}

{#if aba === "opcoes"}
  <!-- ===== Opções ===== -->
  <div class="opcoes">
    <label>
      <span>Quantidade de "maiores arquivos" a guardar</span>
      <input type="number" min="0" max="10000" step="100" bind:value={tp.opcoes.maxMaiores} onchange={mudarOpcao} />
      <small>0 desativa a lista. Vale para as próximas análises.</small>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={tp.opcoes.emDiscoPadrao} onchange={mudarOpcao} />
      Mostrar "tamanho em disco" por padrão
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={tp.opcoes.confirmarLixeira} onchange={mudarOpcao} />
      Pedir confirmação antes de enviar para a Lixeira
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={tp.opcoes.permitirPermanente} onchange={mudarOpcao} />
      Permitir "Excluir permanentemente" (não passa pela Lixeira — não dá para desfazer)
    </label>
  </div>
{:else if ativa && resumo && vista}
  {#if aba === "pastas"}
    <nav class="trilha" aria-label="Caminho">
      <button class="link" onclick={() => voltarPara(0)}>{resumo.raiz}</button>
      {#each ativa.trilha as t, i (i)}
        <span aria-hidden="true">›</span>
        <button class="link" onclick={() => voltarPara(i + 1)}>{t.nome}</button>
      {/each}
      <button class="link direita" onclick={() => vista && revelar(vista.caminho)}>Mostrar no Explorer</button>
    </nav>
  {/if}

  {#if selecionadas.length}
    <p class="selinfo">{selecionadas.length} selecionado(s) · {bytes(totalSel(selecionadas))} — clique direito para ações</p>
  {/if}

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="tabela" bind:this={tabela} tabindex="0" role="grid" aria-multiselectable="true" aria-label="Itens" onkeydown={teclado}>
    <table>
      <thead>
        <tr>
          {#if aba === "pastas"}
            <th aria-sort={ariaSort("nome")}><button onclick={() => ordenarPor("nome")}>Nome{seta("nome")}</button></th>
            <th class="num" aria-sort={ariaSort("tamanho")}><button onclick={() => ordenarPor("tamanho")}>Tamanho{seta("tamanho")}</button></th>
            <th class="pct" aria-sort={ariaSort("tamanho")}><button onclick={() => ordenarPor("tamanho")}>% da pasta</button></th>
            <th class="num" aria-sort={ariaSort("arquivos")}><button onclick={() => ordenarPor("arquivos")}>Arquivos{seta("arquivos")}</button></th>
            <th class="num" aria-sort={ariaSort("pastas")}><button onclick={() => ordenarPor("pastas")}>Pastas{seta("pastas")}</button></th>
            <th aria-sort={ariaSort("modificado")}><button onclick={() => ordenarPor("modificado")}>Modificado{seta("modificado")}</button></th>
          {:else}
            <th aria-sort={ariaSort("nome")}><button onclick={() => ordenarPor("nome")}>Nome{seta("nome")}</button></th>
            <th aria-sort={ariaSort("caminho")}><button onclick={() => ordenarPor("caminho")}>Pasta{seta("caminho")}</button></th>
            <th class="num" aria-sort={ariaSort("tamanho")}><button onclick={() => ordenarPor("tamanho")}>Tamanho{seta("tamanho")}</button></th>
            <th aria-sort={ariaSort("modificado")}><button onclick={() => ordenarPor("modificado")}>Modificado{seta("modificado")}</button></th>
          {/if}
        </tr>
      </thead>
      <tbody>
        {#each linhas as l, i (l.chave)}
          {@const sel = selecao.has(l.chave)}
          <tr
            class:sel
            aria-selected={sel}
            onclick={(e) => clicarLinha(e, i)}
            ondblclick={() => duploClique(l)}
            oncontextmenu={(e) => abrirMenu(e, i)}
          >
            {#if l.pasta}
              {@const f = l.pasta}
              {@const p = percentual(tam(l), tam(vista))}
              <td class="nome">
                {#if f.link}🔗{:else if f.estado === "sem-acesso"}🔒{:else}📁{/if}
                {l.nome}
                {#if f.link}<small>{f.link === "juncao" ? "junção" : "link simbólico"}</small>{/if}
                {#if f.estado === "sem-acesso"}<small>sem acesso</small>{/if}
              </td>
              <td class="num">{bytes(tam(l))}</td>
              <td class="pct">
                <span class="trilho" aria-hidden="true"><span style:width="{p}%"></span></span>
                <span class="pctn">{p.toLocaleString("pt-BR", { maximumFractionDigits: 1 })}%</span>
              </td>
              <td class="num">{numero(f.arquivos)}</td>
              <td class="num">{numero(f.pastas)}</td>
              <td>{data(f.modificado_ms)}</td>
            {:else}
              <td class="nome">📄 {l.nome}</td>
              <td class="dir" title={l.caminho}>{l.caminho.slice(0, l.caminho.lastIndexOf("\\"))}</td>
              <td class="num">{bytes(tam(l))}</td>
              <td>{data(l.modificado_ms)}</td>
            {/if}
          </tr>
        {/each}
        {#if aba === "pastas" && vista.arquivos_diretos > 0}
          {@const td = emDisco ? vista.em_disco_diretos : vista.tamanho_diretos}
          {@const p = percentual(td, tam(vista))}
          <tr class="diretos">
            <td class="nome">📄 {numero(vista.arquivos_diretos)} arquivo(s) nesta pasta</td>
            <td class="num">{bytes(td)}</td>
            <td class="pct">
              <span class="trilho" aria-hidden="true"><span style:width="{p}%"></span></span>
              <span class="pctn">{p.toLocaleString("pt-BR", { maximumFractionDigits: 1 })}%</span>
            </td>
            <td class="num">{numero(vista.arquivos_diretos)}</td>
            <td></td>
            <td></td>
          </tr>
        {/if}
        {#if linhas.length === 0 && !(aba === "pastas" && vista.arquivos_diretos > 0)}
          <tr><td colspan="6" class="vazio">Nada aqui</td></tr>
        {/if}
      </tbody>
    </table>
  </div>
{:else if tp.analises.length === 0}
  <p class="dica">Escolha uma unidade (duplo clique analisa direto) ou uma pasta e clique em <strong>Analisar</strong>. Cada análise fica numa aba acima e você pode alternar entre elas sem analisar de novo.</p>
{/if}

{#if menu}
  <MenuContexto x={menu.x} y={menu.y} itens={itensMenu} fechar={() => { menu = null; tabela?.focus(); }} />
{/if}

{#if confirmacao}
  {@const c = confirmacao}
  <Confirmar
    titulo={c.permanente ? "Excluir permanentemente?" : "Enviar para a Lixeira?"}
    textoConfirmar={c.permanente ? "Excluir permanentemente" : "Enviar para a Lixeira"}
    perigo
    confirmar={() => executarExclusao(c.permanente, c.linhas)}
    cancelar={() => (confirmacao = null)}
  >
    <p>
      {c.linhas.length} item(ns), {bytes(totalSel(c.linhas))}.
      {#if c.permanente}<strong>Isso não pode ser desfeito.</strong>{:else}Você pode restaurar pela Lixeira.{/if}
    </p>
    <ul class="lista-conf">
      {#each c.linhas.slice(0, 8) as l (l.chave)}<li>{l.caminho}</li>{/each}
      {#if c.linhas.length > 8}<li>… e mais {c.linhas.length - 8}</li>{/if}
    </ul>
  </Confirmar>
{/if}

<style>
  .unidades {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-bottom: 10px;
  }
  .unidade {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 3px;
    min-width: 170px;
    padding: 8px 10px;
    text-align: left;
  }
  .unidade.ativo,
  .abas button.ativo,
  .chip.ativo {
    border-color: var(--destaque);
  }
  .unidade.ativo .u-nome,
  .abas button.ativo,
  .chip.ativo button:first-child {
    color: var(--destaque);
  }
  .u-nome {
    font-weight: 600;
  }
  .u-barra {
    height: 5px;
    border-radius: 3px;
    background: var(--trilho);
    overflow: hidden;
  }
  .u-barra span {
    display: block;
    height: 100%;
    background: var(--destaque);
  }
  .u-barra span.cheio {
    background: var(--perigo);
  }
  .u-livre {
    font-size: 0.75rem;
    color: var(--texto-fraco);
  }
  .barra {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .caminho {
    flex: 1;
    min-width: 220px;
  }
  .erro {
    color: var(--perigo);
    white-space: pre-line;
  }
  .aviso-ok {
    color: var(--texto-fraco);
  }
  .analises {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 14px;
  }
  .chip {
    display: flex;
    border: 1px solid var(--borda);
    border-radius: 999px;
    overflow: hidden;
  }
  .chip button {
    border: none;
    border-radius: 0;
    background: var(--superficie);
  }
  .chip small {
    color: var(--texto-fraco);
    margin-left: 4px;
  }
  .chip .x {
    padding: 0 10px;
    color: var(--texto-fraco);
  }
  .status {
    color: var(--texto-fraco);
    font-size: 0.85rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .resumo {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 24px;
    margin: 16px 0 12px;
  }
  .resumo div {
    display: flex;
    flex-direction: column;
  }
  .resumo span {
    font-size: 0.8rem;
    color: var(--texto-fraco);
  }
  .resumo strong {
    font-size: 1.15rem;
    font-variant-numeric: tabular-nums;
  }
  .resumo .alerta strong {
    color: var(--aviso);
  }
  .reanalisar {
    margin-left: auto;
  }
  .abas {
    display: flex;
    gap: 6px;
    align-items: center;
    border-bottom: 1px solid var(--borda);
    padding-bottom: 8px;
    margin-top: 12px;
  }
  .opcao {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--texto-fraco);
    font-size: 0.85rem;
  }
  .direita {
    margin-left: auto;
  }
  .opcoes {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 0;
    max-width: 560px;
  }
  .opcoes label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .opcoes label.check {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .opcoes input[type="number"] {
    width: 140px;
  }
  .opcoes small {
    color: var(--texto-fraco);
  }
  .trilha {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin: 12px 0 8px;
    color: var(--texto-fraco);
  }
  .link {
    border: none;
    background: none;
    color: var(--destaque);
    padding: 0;
  }
  .selinfo {
    margin: 4px 0 6px;
    font-size: 0.85rem;
    color: var(--texto-fraco);
  }
  .tabela {
    outline: none;
    border-radius: 6px;
  }
  .tabela:focus-visible {
    box-shadow: 0 0 0 2px var(--destaque);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.9rem;
    user-select: none;
  }
  th {
    text-align: left;
    border-bottom: 1px solid var(--borda);
    padding: 0;
  }
  th button {
    width: 100%;
    border: none;
    background: none;
    border-radius: 0;
    padding: 6px 8px;
    font-weight: 600;
    color: var(--texto-fraco);
    text-align: inherit;
    white-space: nowrap;
  }
  th button:hover {
    color: var(--texto);
  }
  th.num button {
    text-align: right;
  }
  td {
    padding: 5px 8px;
    border-bottom: 1px solid var(--borda);
    vertical-align: middle;
  }
  tbody tr {
    cursor: default;
  }
  tbody tr:hover {
    background: var(--fundo);
  }
  tbody tr.sel {
    background: color-mix(in srgb, var(--destaque) 18%, transparent);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .nome,
  .dir {
    max-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nome {
    width: 40%;
  }
  .dir {
    width: 35%;
    color: var(--texto-fraco);
  }
  .nome small {
    color: var(--texto-fraco);
    margin-left: 6px;
  }
  .pct {
    width: 160px;
    white-space: nowrap;
  }
  .pctn {
    font-size: 0.8rem;
    color: var(--texto-fraco);
    font-variant-numeric: tabular-nums;
  }
  .trilho {
    display: inline-block;
    width: 90px;
    height: 6px;
    border-radius: 3px;
    background: var(--trilho);
    overflow: hidden;
    vertical-align: middle;
    margin-right: 6px;
  }
  .trilho span {
    display: block;
    height: 100%;
    background: var(--destaque);
  }
  .diretos td {
    color: var(--texto-fraco);
  }
  .vazio,
  .dica {
    text-align: center;
    color: var(--texto-fraco);
  }
  .dica {
    padding: 24px 0 8px;
  }
  .lista-conf {
    font-size: 0.85rem;
    color: var(--texto-fraco);
    padding-left: 18px;
    word-break: break-all;
  }
</style>
