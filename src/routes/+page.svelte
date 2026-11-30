<script lang="ts">
  import { onMount } from "svelte";
  import { api, type ModuloInfo } from "$lib/api";
  import { tarefas } from "$lib/tarefas.svelte";
  import BarraTarefa from "$lib/componentes/BarraTarefa.svelte";
  import Exemplo from "$lib/modulos/Exemplo.svelte";
  import Planejado from "$lib/modulos/Planejado.svelte";
  import TamanhoPastas from "$lib/modulos/TamanhoPastas.svelte";
  import Instalador from "$lib/modulos/Instalador.svelte";

  type Tema = "sistema" | "claro" | "escuro";

  // Telas implementadas, por id de módulo. Módulos sem tela usam <Planejado>.
  const telas: Record<string, typeof Exemplo> = {
    exemplo: Exemplo,
    tamanho_pastas: TamanhoPastas,
    instalador: Instalador,
  };

  let modulos = $state<ModuloInfo[]>([]);
  let ativoId = $state<string>("exemplo");
  let tema = $state<Tema>("sistema");
  let erro = $state<string | null>(null);

  const ativo = $derived(modulos.find((m) => m.id === ativoId));
  const temTarefas = $derived(tarefas.lista.length > 0);

  onMount(async () => {
    try {
      await tarefas.iniciarEscuta();
      modulos = await api.modulosListar();
      tema = (await api.configObter<Tema>("tema")) ?? "sistema";
      const ultimo = await api.configObter<string>("ultimoModulo");
      if (ultimo && modulos.some((m) => m.id === ultimo)) ativoId = ultimo;
    } catch (e) {
      erro = String(e);
    }
  });

  $effect(() => {
    document.documentElement.dataset.tema = tema;
  });

  function abrir(id: string) {
    ativoId = id;
    api.configDefinir("ultimoModulo", id);
  }

  function mudarTema(t: Tema) {
    tema = t;
    api.configDefinir("tema", t);
  }
</script>

<div class="app">
  <nav aria-label="Módulos">
    <div class="marca">KYRO</div>
    <ul>
      {#each modulos as m (m.id)}
        <li>
          <button
            class="item"
            class:ativo={m.id === ativoId}
            class:planejado={m.status === "planejado"}
            aria-current={m.id === ativoId ? "page" : undefined}
            onclick={() => abrir(m.id)}
          >
            <span class="ico" aria-hidden="true">{m.icone}</span>
            <span class="nome">{m.nome}</span>
            {#if m.status !== "estavel"}<span class="selo">{m.status}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
    <div class="tema">
      <label for="tema">Tema</label>
      <select id="tema" value={tema} onchange={(e) => mudarTema(e.currentTarget.value as Tema)}>
        <option value="sistema">Sistema</option>
        <option value="claro">Claro</option>
        <option value="escuro">Escuro</option>
      </select>
    </div>
  </nav>

  <main>
    {#if erro}
      <p class="erro">Não foi possível iniciar: {erro}</p>
    {:else if ativo}
      <header>
        <h1>{ativo.icone} {ativo.nome}</h1>
        <p>{ativo.descricao}</p>
      </header>
      <section class="conteudo">
        {#if telas[ativo.id] && ativo.status !== "planejado"}
          {@const Tela = telas[ativo.id]}
          <Tela />
        {:else}
          <Planejado modulo={ativo} />
        {/if}
      </section>
    {/if}
  </main>

  {#if temTarefas}
    <aside aria-label="Tarefas">
      <div class="aside-topo">
        <h2>Tarefas</h2>
        <button class="link" onclick={() => tarefas.limparFinalizadas()}>Limpar</button>
      </div>
      {#each tarefas.lista as t (t.id)}
        <BarraTarefa tarefa={t} />
      {/each}
    </aside>
  {/if}
</div>

<style>
  :global(:root) {
    --fundo: #f6f7f9;
    --superficie: #ffffff;
    --lateral: #eceef2;
    --borda: #d9dde3;
    --texto: #1b1f24;
    --texto-fraco: #5b6470;
    --destaque: #2f6fed;
    --destaque-texto: #ffffff;
    --trilho: #e2e6eb;
    --aviso: #c98a00;
    --perigo: #d14343;
    color-scheme: light;
  }
  :global(:root[data-tema="escuro"]) {
    --fundo: #15181c;
    --superficie: #1d2126;
    --lateral: #111417;
    --borda: #2d333a;
    --texto: #e6e9ed;
    --texto-fraco: #9aa4b0;
    --destaque: #5b8ff9;
    --destaque-texto: #0b0d10;
    --trilho: #2d333a;
    --aviso: #e0a82e;
    --perigo: #ef6b6b;
    color-scheme: dark;
  }
  @media (prefers-color-scheme: dark) {
    :global(:root[data-tema="sistema"]) {
      --fundo: #15181c;
      --superficie: #1d2126;
      --lateral: #111417;
      --borda: #2d333a;
      --texto: #e6e9ed;
      --texto-fraco: #9aa4b0;
      --destaque: #5b8ff9;
      --destaque-texto: #0b0d10;
      --trilho: #2d333a;
      --aviso: #e0a82e;
      --perigo: #ef6b6b;
      color-scheme: dark;
    }
  }
  :global(*) {
    box-sizing: border-box;
  }
  :global(body) {
    margin: 0;
    background: var(--fundo);
    color: var(--texto);
    font: 14px/1.5 "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  }
  :global(button),
  :global(input),
  :global(select) {
    font: inherit;
    color: inherit;
    background: var(--superficie);
    border: 1px solid var(--borda);
    border-radius: 6px;
    padding: 5px 10px;
  }
  :global(button) {
    cursor: pointer;
  }
  :global(button:hover) {
    border-color: var(--texto-fraco);
  }
  :global(button:focus-visible),
  :global(input:focus-visible),
  :global(select:focus-visible) {
    outline: 2px solid var(--destaque);
    outline-offset: 1px;
  }
  :global(button.primario) {
    background: var(--destaque);
    color: var(--destaque-texto);
    border-color: var(--destaque);
  }
  :global(button.perigo) {
    color: var(--perigo);
  }
  :global(code) {
    font-family: "Cascadia Mono", Consolas, monospace;
    font-size: 0.9em;
  }

  .app {
    display: grid;
    grid-template-columns: 220px 1fr auto;
    height: 100vh;
  }
  nav {
    background: var(--lateral);
    border-right: 1px solid var(--borda);
    display: flex;
    flex-direction: column;
    padding: 12px 8px;
    overflow-y: auto;
  }
  .marca {
    font-weight: 700;
    font-size: 1.1rem;
    padding: 4px 10px 12px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    flex: 1;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: transparent;
    padding: 7px 10px;
    text-align: left;
  }
  .item:hover {
    background: var(--superficie);
  }
  .item.ativo {
    background: var(--superficie);
    box-shadow: inset 3px 0 0 var(--destaque);
  }
  .item.planejado .nome {
    color: var(--texto-fraco);
  }
  .nome {
    flex: 1;
  }
  .selo {
    font-size: 0.7rem;
    color: var(--texto-fraco);
    border: 1px solid var(--borda);
    border-radius: 999px;
    padding: 0 6px;
  }
  .tema {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px 0;
    font-size: 0.8rem;
    color: var(--texto-fraco);
  }
  main {
    overflow-y: auto;
    padding: 24px 32px;
    min-width: 0;
  }
  header h1 {
    margin: 0;
    font-size: 1.5rem;
  }
  header p {
    margin: 4px 0 20px;
    color: var(--texto-fraco);
  }
  .conteudo {
    background: var(--superficie);
    border: 1px solid var(--borda);
    border-radius: 10px;
    padding: 20px;
  }
  aside {
    width: 300px;
    border-left: 1px solid var(--borda);
    padding: 16px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .aside-topo {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .aside-topo h2 {
    margin: 0;
    font-size: 1rem;
  }
  .link {
    border: none;
    background: none;
    color: var(--destaque);
    padding: 0;
  }
  .erro {
    color: var(--perigo);
  }
</style>
