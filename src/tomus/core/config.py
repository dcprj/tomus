"""Configuração do Tomus usando pydantic-settings com fontes TOML aninhadas.

Ordem de precedência (maior para menor):
    1. init_settings (flags da CLI passadas diretamente ao construtor)
    2. env_settings (variáveis de ambiente)
    3. local_toml_settings (./tomus.toml)
    4. global_toml_settings (~/.config/tomus/config.toml)
"""

from __future__ import annotations

import logging
import os
from pathlib import Path
from typing import Any

from pydantic import AliasChoices, ConfigDict, Field, field_validator
from pydantic_settings import (
    BaseSettings,
    PydanticBaseSettingsSource,
    TomlConfigSettingsSource,
)

from tomus.core.file_security import set_restrictive_file_permissions

# Caminho global do arquivo de configuração do usuário
GLOBAL_CONFIG_DIR = Path.home() / ".config" / "tomus"
GLOBAL_CONFIG_PATH = GLOBAL_CONFIG_DIR / "config.toml"

# Nome do arquivo de configuração local no diretório corrente
LOCAL_CONFIG_FILENAME = "tomus.toml"

# Permissão restrita para o arquivo de configuração gerado (apenas o dono lê/escreve)
CONFIG_FILE_MODE = 0o600


class GeneralConfig(BaseSettings):
    """Seção [general] do config.toml."""

    model_config = ConfigDict(populate_by_name=True, extra="ignore")

    recursive: bool = Field(
        default=True,
        description="Varredura recursiva da pasta de origem (true) ou plano (false).",
    )
    file_operation: str = Field(
        default="copy",
        description='Operação padrão: "copy" (copiar) ou "move" (mover).',
    )
    confidence_min: float = Field(
        default=0.70,
        ge=0.0,
        le=1.0,
        description="Limiar mínimo de confiança (0.0 a 1.0) para organização automática.",
    )
    workers: int = Field(
        default=1,
        ge=1,
        description="Número de workers para chamadas de rede (1 = sequencial).",
    )
    use_cache: bool = Field(
        default=True,
        description="Ativar cache local SQLite por SHA-256.",
    )

    @field_validator("file_operation")
    @classmethod
    def _validate_file_operation(cls, value: str) -> str:
        if value not in ("copy", "move"):
            raise ValueError('file_operation deve ser "copy" ou "move"')
        return value


class LLMConfig(BaseSettings):
    """Seção [llm] do config.toml."""

    model_config = ConfigDict(populate_by_name=True, extra="ignore")

    provider: str = Field(
        default="gemini",
        validation_alias=AliasChoices("provider", "default_provider"),
        description="Provedor de classificação padrão (MVP implementa 'gemini').",
    )
    fallback_chain: list[str] = Field(
        default_factory=lambda: ["nvidia", "claude", "deepseek", "groq"],
        description="Cadeia de fallback de provedores quando o padrão falha. O Groq fica por último por ter cota gratuita restrita (8.000 TPM).",
    )
    model: str = Field(
        default="gemini-3.5-flash",
        description="Modelo padrão do provedor.",
    )
    providers: dict[str, dict[str, Any]] = Field(
        default_factory=dict,
        description="Configurações específicas por provedor (ex: providers.deepseek.model).",
    )


class ApiKeysConfig(BaseSettings):
    """Seção [api_keys] do config.toml."""

    model_config = ConfigDict(populate_by_name=True, extra="ignore")

    gemini_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "gemini_api_keys", "gemini_api_key",
            "TOMUS_GEMINI_API_KEYS", "GEMINI_API_KEY",
        ),
        description="Chave(s) de API do provedor de LLM (Gemini).",
    )
    google_books_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "google_books_api_keys", "google_books_api_key",
            "TOMUS_GOOGLE_BOOKS_API_KEYS", "GOOGLE_BOOKS_API_KEY",
        ),
        description="Chave(s) de API do Google Books.",
    )
    openalex_polite_email: str = Field(
        default="",
        validation_alias=AliasChoices(
            "openalex_polite_email", "TOMUS_OPENALEX_POLITE_EMAIL", "OPENALEX_POLITE_EMAIL"
        ),
        description="E-mail opcional para uso do Polite Pool do OpenAlex.",
    )
    openalex_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "openalex_api_keys", "openalex_api_key",
            "TOMUS_OPENALEX_API_KEYS", "OPENALEX_API_KEY",
        ),
        description="Chave(s) de API do OpenAlex (alternativa ao e-mail polite para autenticação).",
    )
    nvidia_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "nvidia_api_keys", "nvidia_api_key",
            "TOMUS_NVIDIA_API_KEYS", "NVIDIA_API_KEY",
        ),
        description="Chave(s) de API da NVIDIA (NVIDIA NIM / build.nvidia.com).",
    )
    deepseek_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "deepseek_api_keys", "deepseek_api_key",
            "TOMUS_DEEPSEEK_API_KEYS", "DEEPSEEK_API_KEY",
        ),
        description="Chave(s) de API da DeepSeek.",
    )
    claude_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "claude_api_keys", "claude_api_key",
            "TOMUS_CLAUDE_API_KEYS", "CLAUDE_API_KEY", "ANTHROPIC_API_KEY",
        ),
        description="Chave(s) de API da Anthropic Claude.",
    )
    groq_api_key: str | list[str] = Field(
        default="",
        validation_alias=AliasChoices(
            "groq_api_keys", "groq_api_key",
            "TOMUS_GROQ_API_KEYS", "GROQ_API_KEY",
        ),
        description="Chave(s) de API da Groq.",
    )

    @field_validator("gemini_api_key", "google_books_api_key", "nvidia_api_key",
                     "deepseek_api_key", "claude_api_key", "groq_api_key",
                     "openalex_api_key",
                     mode="before")
    @classmethod
    def _resolve_api_key(cls, value: str | list[str] | None) -> str:
        """Preserva múltiplas chaves (se lista, junta com vírgula) para suporte ao pool."""
        if isinstance(value, list):
            return ", ".join(value) if value else ""
        return value or ""


class AppConfig(BaseSettings):
    """Configuração principal do Tomus.

    Composto pelos submodelos general: GeneralConfig, llm: LLMConfig e
    api_keys: ApiKeysConfig.
    """

    general: GeneralConfig = Field(default_factory=GeneralConfig)
    llm: LLMConfig = Field(default_factory=LLMConfig)
    api_keys: ApiKeysConfig = Field(default_factory=ApiKeysConfig)

    model_config = ConfigDict(
        populate_by_name=True,
        extra="ignore",
    )

    @classmethod
    def settings_customise_sources(
        cls,
        settings_cls: type[BaseSettings],
        init_settings: PydanticBaseSettingsSource,
        env_settings: PydanticBaseSettingsSource,
        dotenv_settings: PydanticBaseSettingsSource,
        file_secret_settings: PydanticBaseSettingsSource,
    ) -> tuple[PydanticBaseSettingsSource, ...]:
        local_toml = LocalTomlSettingsSource(settings_cls)
        global_toml = GlobalTomlSettingsSource(settings_cls)
        # SEN-03: precedência de segurança ENV > TOML local > TOML global.
        # Variáveis de ambiente devem prevalecer sobre ./tomus.toml para
        # evitar que um arquivo local sobregrave credenciais definidas em
        # produção/CI.
        return (
            init_settings,
            env_settings,
            local_toml,
            global_toml,
        )


_ENV_KEY_MAP: dict[str, tuple[str, ...]] = {
    "gemini_api_key": ("TOMUS_GEMINI_API_KEY", "BIBLIOTEC_GEMINI_API_KEY", "GEMINI_API_KEY"),
    "google_books_api_key": ("TOMUS_GOOGLE_BOOKS_API_KEY", "GOOGLE_BOOKS_API_KEY"),
    "openalex_polite_email": ("TOMUS_OPENALEX_POLITE_EMAIL", "OPENALEX_POLITE_EMAIL"),
    "openalex_api_key": ("TOMUS_OPENALEX_API_KEY", "OPENALEX_API_KEY"),
    "nvidia_api_key": ("TOMUS_NVIDIA_API_KEY", "NVIDIA_API_KEY"),
    "deepseek_api_key": ("TOMUS_DEEPSEEK_API_KEY", "DEEPSEEK_API_KEY"),
    "claude_api_key": ("TOMUS_CLAUDE_API_KEY", "CLAUDE_API_KEY", "ANTHROPIC_API_KEY"),
    "groq_api_key": ("TOMUS_GROQ_API_KEY", "GROQ_API_KEY"),
}

# Ordem canônica de precedência de variáveis de ambiente para a chave do Gemini.
# TOMUS_GEMINI_API_KEY > BIBLIOTEC_GEMINI_API_KEY > GEMINI_API_KEY.
# TOMUS_GEMINI_API_KEYS (pool múltiplo) é preservada separadamente em ApiKeysConfig.
GEMINI_ENV_KEYS: tuple[str, ...] = (
    "TOMUS_GEMINI_API_KEY",
    "BIBLIOTEC_GEMINI_API_KEY",
    "GEMINI_API_KEY",
)


def resolve_gemini_api_key() -> str:
    """Resolver a chave do Gemini a partir do ambiente na ordem canônica.

    Retorna o valor da primeira variável definida entre:
      TOMUS_GEMINI_API_KEY > BIBLIOTEC_GEMINI_API_KEY > GEMINI_API_KEY.
    Retorna string vazia se nenhuma estiver definida.
    """
    for env_var in GEMINI_ENV_KEYS:
        valor = os.environ.get(env_var, "").strip()
        if valor:
            return valor
    return ""


class FilteredTomlSettingsSource(TomlConfigSettingsSource):
    """TomlConfigSettingsSource que ignora valores vazios (strings vazias) e
    chaves com variáveis de ambiente ativas para respeitar a precedência
    ENV > Local TOML > Global TOML.
    """

    def __call__(self) -> dict[str, Any]:
        data = super().__call__()
        data = self._remove_empty_strings(data)
        data = self._filter_env_overrides(data)
        data = self._normalize_aliases(data)
        return data

    @staticmethod
    def _normalize_aliases(data: dict[str, Any]) -> dict[str, Any]:
        if "llm" in data and isinstance(data["llm"], dict):
            if "default_provider" in data["llm"] and "provider" not in data["llm"]:
                data["llm"]["provider"] = data["llm"]["default_provider"]
        return data

    @staticmethod
    def _filter_env_overrides(data: dict[str, Any]) -> dict[str, Any]:
        if "api_keys" not in data:
            data["api_keys"] = {}
        if isinstance(data["api_keys"], dict):
            for field, env_vars in _ENV_KEY_MAP.items():
                for env_var in env_vars:
                    valor = os.environ.get(env_var)
                    if valor:
                        data["api_keys"][field] = valor
        return data

    @staticmethod
    def _remove_empty_strings(data: dict[str, Any]) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for key, value in data.items():
            if isinstance(value, dict):
                nested = FilteredTomlSettingsSource._remove_empty_strings(value)
                if nested:
                    result[key] = nested
            elif value != "":
                result[key] = value
        return result


class LocalTomlSettingsSource(FilteredTomlSettingsSource):
    """Fonte TOML local: ./tomus.toml."""

    def __init__(self, settings_cls: type[BaseSettings]) -> None:
        super().__init__(settings_cls, toml_file=LOCAL_CONFIG_FILENAME)


class GlobalTomlSettingsSource(FilteredTomlSettingsSource):
    """Fonte TOML global: ~/.config/tomus/config.toml."""

    def __init__(self, settings_cls: type[BaseSettings]) -> None:
        global_path = Path.home() / ".config" / "tomus" / "config.toml"
        super().__init__(settings_cls, toml_file=str(global_path))

    def __call__(self) -> dict[str, Any]:
        # Se um tomus.toml local estiver presente no diretório atual, ele prevalece
        if Path(LOCAL_CONFIG_FILENAME).exists():
            return {}
        return super().__call__()


def mask_key(value: str) -> str:
    """Mascarar uma chave de API para exibição segura."""
    if not value:
        return ""
    if len(value) <= 4:
        return "****"
    return f"****{value[-4:]}"


def generate_config_template() -> str:
    """Gerar o template TOML comentado para config.toml."""
    return """# Arquivo de configuração do Tomus (~/.config/tomus/config.toml)
# Ou ./tomus.toml para configuração local do diretório corrente

[general]
# Modo de varredura da pasta de origem: true = recursivo (padrão), false = plano
recursive = true
# Operação padrão nos arquivos: "copy" (copiar) ou "move" (mover)
file_operation = "copy"
# Limiar mínimo de confiança (0.0 a 1.0) para organizar automaticamente
confidence_min = 0.70
# Número de workers (1 = execução sequencial padrão segura para OCR e SQLite)
workers = 1
# Ativar cache local SQLite por SHA-256 (~/.cache/tomus/state.db)
use_cache = true

[llm]
# Provedor de classificação (MVP implementa "gemini")
provider = "gemini"
# Alias para provider (retrocompatibilidade)
default_provider = "gemini"
# Cadeia de fallback de provedores quando o padrão falha
# O Groq fica por último por ter cota gratuita restrita (8.000 TPM).
fallback_chain = ["nvidia", "claude", "deepseek", "groq"]
# Modelo padrão do provedor
model = "gemini-3.5-flash"

# Configurações específicas por provedor (exemplo comentado)
#[llm.providers.gemini]
#model = "gemini-3.5-flash"

#[llm.providers.groq]
#model = "openai/gpt-oss-120b"

#[llm.providers.nvidia]
#model = "nvidia/nemotron-3.5-super-vl-120b-a12b"

#[llm.providers.deepseek]
#model = "deepseek-flash"

[api_keys]
# Chaves de API do provedor de LLM e serviços de busca acadêmica
gemini_api_key = ""
google_books_api_key = ""
# E-mail opcional para uso do Polite Pool do OpenAlex (até 10 req/s)
openalex_polite_email = ""
# Chave de API do OpenAlex (alternativa ao e-mail polite para autenticação)
openalex_api_key = ""
# Chave da API da NVIDIA (NVIDIA NIM / build.nvidia.com)
nvidia_api_key = ""
# Chave de API da DeepSeek
deepseek_api_key = ""
# Chave de API da Anthropic Claude (também aceita ANTHROPIC_API_KEY via env)
claude_api_key = ""
# Chave de API da Groq
groq_api_key = ""
"""


_logger = logging.getLogger(__name__)


def init_config_file(local: bool = False) -> Path:
    """Criar o arquivo config.toml comentado com permissão 0600.

    Quando local=True, escreve ./tomus.toml; caso contrário,
    escreve ~/.config/tomus/config.toml.
    """
    if local:
        target = Path.cwd() / LOCAL_CONFIG_FILENAME
    else:
        GLOBAL_CONFIG_DIR.mkdir(parents=True, exist_ok=True)
        target = GLOBAL_CONFIG_PATH

    content = generate_config_template()
    target.write_text(content, encoding="utf-8")
    if not set_restrictive_file_permissions(target):
        _logger.warning(
            "Permissão restrita 0600 não pôde ser aplicada em %s; "
            "o arquivo pode ficar acessível a outros usuários do sistema.",
            target,
        )
    return target
