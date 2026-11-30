<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    titulo,
    textoConfirmar = "Confirmar",
    perigo = false,
    confirmar,
    cancelar,
    children,
  }: {
    titulo: string;
    textoConfirmar?: string;
    perigo?: boolean;
    confirmar: () => void;
    cancelar: () => void;
    children: Snippet;
  } = $props();

  let dialogo = $state<HTMLDialogElement>();

  $effect(() => {
    dialogo?.showModal();
  });
</script>

<dialog
  bind:this={dialogo}
  aria-labelledby="titulo-confirmar"
  oncancel={(e) => {
    e.preventDefault();
    cancelar();
  }}
>
  <h2 id="titulo-confirmar">{titulo}</h2>
  <div class="corpo">{@render children()}</div>
  <div class="botoes">
    <button onclick={cancelar}>Cancelar</button>
    <button class={perigo ? "perigo-cheio" : "primario"} onclick={confirmar}>{textoConfirmar}</button>
  </div>
</dialog>

<style>
  dialog {
    border: 1px solid var(--borda);
    border-radius: 10px;
    background: var(--superficie);
    color: var(--texto);
    padding: 20px;
    width: min(480px, calc(100vw - 32px));
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.35);
  }
  h2 {
    margin: 0 0 10px;
    font-size: 1.1rem;
  }
  .corpo {
    max-height: 50vh;
    overflow: auto;
  }
  .botoes {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  .perigo-cheio {
    background: var(--perigo);
    border-color: var(--perigo);
    color: #fff;
  }
</style>
