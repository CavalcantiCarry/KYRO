<script lang="ts">
  import { api } from "$lib/api";
  import { tarefas } from "$lib/tarefas.svelte";

  let segundos = $state(5);

  async function iniciar() {
    const ms = Math.round(segundos * 1000);
    const id = await api.exemploIniciar(ms);
    tarefas.registrar(id, `Exemplo (${segundos} s)`);
  }
</script>

<p>
  Roda uma tarefa simulada em segundo plano para testar progresso, pausa e cancelamento. Use
  13 segundos para simular um erro.
</p>

<div class="linha">
  <label>
    Duração (segundos)
    <input type="number" min="0.1" max="600" step="0.5" bind:value={segundos} />
  </label>
  <button class="primario" onclick={iniciar}>Iniciar tarefa</button>
</div>

<style>
  .linha {
    display: flex;
    align-items: end;
    gap: 12px;
    flex-wrap: wrap;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.85rem;
    color: var(--texto-fraco);
  }
  input {
    width: 140px;
  }
</style>
