// Estado reativo das tarefas em segundo plano, alimentado pelos eventos do Rust.
import { listen } from "@tauri-apps/api/event";
import { api, type EventoFim, type EventoProgresso } from "./api";

export type EstadoTarefa = "rodando" | "pausada" | "concluida" | "cancelada" | "erro";

export interface Tarefa {
  id: number;
  titulo: string;
  estado: EstadoTarefa;
  fracao: number | null;
  mensagem: string;
  resultado?: unknown;
}

class GerenciadorTarefas {
  lista = $state<Tarefa[]>([]);
  #iniciado = false;

  async iniciarEscuta() {
    if (this.#iniciado) return;
    this.#iniciado = true;
    await listen<EventoProgresso>("tarefa:progresso", ({ payload }) => {
      const t = this.buscar(payload.id);
      if (!t) return;
      t.fracao = payload.fracao;
      t.mensagem = payload.mensagem;
    });
    await listen<EventoFim>("tarefa:fim", ({ payload }) => {
      const t = this.buscar(payload.id);
      if (!t) return;
      t.estado = payload.estado;
      if (payload.estado === "concluida") {
        t.fracao = 1;
        t.resultado = payload.resultado;
        t.mensagem = "Concluída";
      } else if (payload.estado === "erro") {
        t.mensagem = payload.mensagem;
      } else {
        t.mensagem = "Cancelada";
      }
    });
  }

  registrar(id: number, titulo: string) {
    this.lista.unshift({ id, titulo, estado: "rodando", fracao: 0, mensagem: "Iniciando…" });
  }

  buscar(id: number) {
    return this.lista.find((t) => t.id === id);
  }

  async cancelar(id: number) {
    await api.tarefaCancelar(id).catch(() => {});
  }

  async alternarPausa(t: Tarefa) {
    const pausar = t.estado === "rodando";
    await api.tarefaPausar(t.id, pausar);
    t.estado = pausar ? "pausada" : "rodando";
  }

  limparFinalizadas() {
    this.lista = this.lista.filter((t) => t.estado === "rodando" || t.estado === "pausada");
  }
}

export const tarefas = new GerenciadorTarefas();
