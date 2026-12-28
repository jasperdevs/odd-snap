//! What the translators run in Python. The same as in the C# app.

/// Downloads the model and turns it into the smaller one that is used.
pub const PREPARE_LOCAL: &str = r##"import os
import shutil
import sys
from pathlib import Path

from ctranslate2.converters import TransformersConverter
from transformers import AutoTokenizer

model_dir = sys.argv[1]
tokenizer_dir = sys.argv[2]
runtime_version_path = sys.argv[3]
runtime_version = sys.argv[4]
model_bin = os.path.join(model_dir, "model.bin")
min_model_bytes = 1024 * 1024

if not os.path.exists(model_bin) or os.path.getsize(model_bin) < min_model_bytes:
    # Convert next to the final folder and move it when done, so stopping halfway never looks finished.
    partial_dir = model_dir + ".partial"
    for leftover in (model_dir, partial_dir):
        if os.path.isdir(leftover):
            shutil.rmtree(leftover)
    Path(model_dir).parent.mkdir(parents=True, exist_ok=True)
    converter = TransformersConverter("facebook/m2m100_418M")
    converter.convert(partial_dir, quantization="int8")
    os.replace(partial_dir, model_dir)
else:
    Path(model_dir).mkdir(parents=True, exist_ok=True)

if os.path.isdir(tokenizer_dir):
    shutil.rmtree(tokenizer_dir)
Path(tokenizer_dir).mkdir(parents=True, exist_ok=True)
tokenizer = AutoTokenizer.from_pretrained("facebook/m2m100_418M", use_fast=False)
tokenizer.save_pretrained(tokenizer_dir)

with open(runtime_version_path, "w", encoding="utf-8") as version_file:
    version_file.write(runtime_version)

print("ok")
"##;

pub const LOCAL: &str = r##"aliases = {
    "nb": "no",
    "he": "he",
    "zh": "zh",
}

def load():
    global langid, tokenizer, available, translator
    import ctranslate2
    import langid
    from transformers import AutoTokenizer

    model_dir, tokenizer_dir = sys.argv[1:3]
    tokenizer = AutoTokenizer.from_pretrained(tokenizer_dir, use_fast=False)
    available = set(tokenizer.lang_code_to_token.keys())
    translator = ctranslate2.Translator(model_dir, device="cpu", compute_type="int8")

def translate(text, from_code, to_code):
    def resolve_language(code):
        code = code.strip().lower()
        if code == "auto":
            code = langid.classify(text)[0].lower()
        code = aliases.get(code, code)
        if code not in available:
            raise SystemExit(f"Language '{code}' is not supported by the open-source local model.")
        return code

    source_language = resolve_language(from_code)
    target_language = resolve_language(to_code)

    tokenizer.src_lang = source_language
    source_tokens = tokenizer.convert_ids_to_tokens(tokenizer.encode(text))
    target_prefix = [tokenizer.lang_code_to_token[target_language]]

    result = translator.translate_batch([source_tokens], target_prefix=[target_prefix], beam_size=4, max_batch_size=1)
    target_tokens = result[0].hypotheses[0]
    if target_tokens and target_tokens[0] == tokenizer.lang_code_to_token[target_language]:
        target_tokens = target_tokens[1:]

    return tokenizer.decode(tokenizer.convert_tokens_to_ids(target_tokens), skip_special_tokens=True)
"##;

pub const ARGOS: &str = r##"def load():
    global tr
    import argostranslate.translate as tr

def translate(text, from_code, to_code):
    # Check if language pack is installed, install if needed
    installed = tr.get_installed_languages()
    from_lang = next((l for l in installed if l.code == from_code), None)
    to_lang = next((l for l in installed if l.code == to_code), None)

    if not from_lang or not to_lang or not from_lang.get_translation(to_lang):
        import argostranslate.package as pkg
        pkg.update_package_index()
        available = pkg.get_available_packages()
        match = next((p for p in available if p.from_code == from_code and p.to_code == to_code), None)
        if not match:
            raise RuntimeError("No Argos language pack is available for this language pair.")
        download_path = match.download()
        pkg.install_from_path(download_path)
        installed = tr.get_installed_languages()
        from_lang = next((l for l in installed if l.code == from_code), None)
        to_lang = next((l for l in installed if l.code == to_code), None)
        if not from_lang or not to_lang or not from_lang.get_translation(to_lang):
            raise RuntimeError("Argos language pack install completed, but the translation pair is still unavailable.")

    return tr.translate(text, from_code, to_code)
"##;
