"""Génère data/assistant.jsonl : exemples de code Rust et de dialogue français.

Sortie déterministe (graine fixe). Licence des exemples : CC0-1.0.
Usage : python tools/generate_assistant_corpus.py
"""
import json
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "assistant.jsonl"
rng = random.Random(20261219)

samples = []
seen = set()
SPLIT = {"train": "train", "val": "validation", "test": "test"}


def add(split, text, instruction=None):
    key = (instruction, text.strip())
    if key in seen:
        return
    seen.add(key)
    row = {
        "source": f"kitten-assistant-{len(samples) + 1}",
        "license": "CC0-1.0",
        "split": SPLIT[split],
        "text": text,
    }
    if instruction is not None:
        row["instruction"] = instruction
    samples.append(row)


def styles(name, params, ret, expr):
    """Quatre mises en forme d'une même fonction."""
    out = [
        f"fn {name}({params}) -> {ret} {{ {expr} }}",
        f"fn {name}({params}) -> {ret} {{\n    {expr}\n}}",
        f"fn {name}({params}) -> {ret} {{\n    return {expr};\n}}",
    ]
    if not expr.startswith("if "):
        out.append(f"fn {name}({params}) -> {ret} {{\n    let result = {expr};\n    result\n}}")
    return out


# (nom, type, expression avec {p}, explications, partition)
UNARY = [
    ("next", "i32", "{p} + 1", ["Ajoute 1 à {p}.", "Renvoie le nombre qui suit {p}."], "train"),
    ("inc", "i32", "{p} + 1", ["Ajoute 1 à {p}.", "Incrémente {p} de 1."], "train"),
    ("twice", "i32", "{p} + {p}", ["Renvoie le double de {p}.", "Calcule deux fois {p}."], "train"),
    ("double", "i32", "{p} + {p}", ["Renvoie le double de {p}.", "Additionne {p} avec lui-même."], "train"),
    ("square", "i32", "{p} * {p}", ["Renvoie le carré de {p}.", "Multiplie {p} par lui-même."], "train"),
    ("negate", "i32", "-{p}", ["Renvoie l’opposé de {p}.", "Change le signe de {p}."], "train"),
    ("inc64", "i64", "{p} + 1", ["Ajoute 1 à {p}.", "Renvoie le nombre qui suit {p}."], "train"),
    ("prev", "i32", "{p} - 1", ["Renvoie le nombre qui précède {p}.", "Retire 1 à {p}."], "val"),
    ("dec", "i32", "{p} - 1", ["Retire 1 à {p}.", "Décrémente {p} de 1."], "val"),
    ("triple", "i32", "{p} + {p} + {p}", ["Renvoie le triple de {p}.", "Additionne {p} trois fois."], "val"),
    ("add_two", "i32", "{p} + 2", ["Ajoute 2 à {p}."], "val"),
    ("dec64", "i64", "{p} - 1", ["Retire 1 à {p}."], "val"),
    ("quadruple", "i32", "{p} + {p} + {p} + {p}", ["Renvoie quatre fois {p}."], "test"),
    ("sub_two", "i32", "{p} - 2", ["Retire 2 à {p}."], "test"),
    ("abs_pow2", "i32", "if {p} < 0 {{ -{p} * -{p} }} else {{ {p} * {p} }}", ["Renvoie le carré de la valeur absolue de {p}."], "test"),
]

# (nom, type, expression avec {a} et {b}, explications, partition, simple)
# simple=True autorise la génération de corrections par remplacement d’opérateur.
BINARY = [
    ("add", "i32", "{a} + {b}", ["Additionne deux entiers et renvoie leur somme.", "Renvoie la somme de {a} et {b}."], "train", True),
    ("sub", "i32", "{a} - {b}", ["Soustrait {b} de {a} et renvoie le résultat.", "Renvoie la différence entre {a} et {b}."], "train", True),
    ("mul", "i32", "{a} * {b}", ["Multiplie deux entiers et renvoie leur produit.", "Renvoie le produit de {a} et {b}."], "train", True),
    ("product", "i32", "{a} * {b}", ["Renvoie le produit de {a} et {b}.", "Calcule {a} fois {b}."], "train", True),
    ("min", "i32", "if {a} < {b} {{ {a} }} else {{ {b} }}", ["Renvoie le plus petit des deux entiers."], "train", False),
    ("max", "i32", "if {a} > {b} {{ {a} }} else {{ {b} }}", ["Renvoie le plus grand des deux entiers."], "train", False),
    ("add64", "i64", "{a} + {b}", ["Additionne deux entiers 64 bits."], "train", True),
    ("minus", "i32", "{a} - {b}", ["Calcule la différence entre {a} et {b}."], "val", True),
    ("times", "i32", "{a} * {b}", ["Multiplie {a} par {b}."], "val", True),
    ("plus", "i32", "{a} + {b}", ["Calcule la somme de {a} et {b}."], "test", True),
    ("remainder", "i32", "{a} % {b}", ["Renvoie le reste de la division de {a} par {b}."], "test", True),
]

TERNARY = [
    ("sum3", "+", ["Additionne trois entiers."], "train"),
    ("product3", "*", ["Multiplie trois entiers."], "train"),
    ("diff3", "-", ["Soustrait b puis c de a."], "test"),
    ("sum4", "+", ["Additionne quatre entiers."], "test"),
]

BOOL = [
    ("is_zero", "{p} == 0", ["Teste si {p} vaut zéro."], "train"),
    ("is_positive", "{p} > 0", ["Teste si {p} est strictement positif."], "train"),
    ("is_even", "{p} % 2 == 0", ["Teste si {p} est pair."], "train"),
    ("is_negative", "{p} < 0", ["Teste si {p} est strictement négatif."], "val"),
    ("is_odd", "{p} % 2 != 0", ["Teste si {p} est impair."], "val"),
    ("is_nonzero", "{p} != 0", ["Teste si {p} est différent de zéro."], "test"),
]

LOOPS = [
    (
        "sum_to",
        "n: i32",
        "fn sum_to(n: i32) -> i32 {\n    let mut total = 0;\n    for i in 0..=n {\n        total += i;\n    }\n    total\n}",
        "Additionne les entiers de 0 à n avec une boucle.",
        "train",
    ),
    (
        "count_down",
        "n: i32",
        "fn count_down(n: i32) {\n    for i in (1..=n).rev() {\n        println!(\"{i}\");\n    }\n}",
        "Affiche les entiers de n jusqu’à 1.",
        "val",
    ),
    (
        "factorial",
        "n: u64",
        "fn factorial(n: u64) -> u64 {\n    let mut result = 1;\n    for i in 1..=n {\n        result *= i;\n    }\n    result\n}",
        "Calcule la factorielle de n avec une boucle.",
        "test",
    ),
]

UNARY_PARAMS = ["n", "x", "v", "value", "number", "input"]
BINARY_PARAMS = [
    ("a", "b"),
    ("x", "y"),
    ("left", "right"),
    ("p", "q"),
    ("first", "second"),
    ("u", "w"),
]


def describe(text, param=None, a=None, b=None):
    if param is not None:
        text = text.replace("{p}", param)
    if a is not None:
        text = text.replace("{a}", a).replace("{b}", b)
    return text


def add_unary():
    for name, ty, expr, expl, split in UNARY:
        for var in UNARY_PARAMS:
            e = expr.format(p=var)
            params = f"{var}: {ty}"
            for style in styles(name, params, ty, e):
                add(split, style)
            for ex in expl:
                add(split, describe(ex, param=var), f"Explique\nfn {name}({params}) -> {ty} {{ {e} }}")


def add_binary():
    for name, ty, expr, expl, split, _ in BINARY:
        for a, b in BINARY_PARAMS:
            e = expr.format(a=a, b=b)
            params = f"{a}: {ty}, {b}: {ty}"
            for style in styles(name, params, ty, e):
                add(split, style)
            for ex in expl:
                add(split, describe(ex, a=a, b=b), f"Explique\nfn {name}({params}) -> {ty} {{ {e} }}")


def add_ternary():
    for name, op, expl, split in TERNARY:
        args = "a: i32, b: i32, c: i32, d: i32" if name == "sum4" else "a: i32, b: i32, c: i32"
        names = "a, b, c, d" if name == "sum4" else "a, b, c"
        e = f" {op} ".join(names.split(", "))
        for style in styles(name, args, "i32", e):
            add(split, style)
        for ex in expl:
            add(split, ex, f"Explique\nfn {name}({args}) -> i32 {{ {e} }}")


def add_bool():
    for name, expr, expl, split in BOOL:
        for var in UNARY_PARAMS[:4]:
            e = expr.format(p=var)
            params = f"{var}: i32"
            for style in styles(name, params, "bool", e):
                add(split, style)
            for ex in expl:
                add(split, describe(ex, param=var), f"Explique\nfn {name}({params}) -> bool {{ {e} }}")


def add_loops():
    for name, _, code, expl, split in LOOPS:
        add(split, code)
        add(split, expl, f"Explique\n{code}")


def add_fixes():
    ops = ["+", "-", "*"]
    for name, _, expr, _, split, simple in BINARY:
        if not simple:
            continue
        good = expr[4]  # "{a} OP {b}" -> caractère à l’index 4
        for bad in ops:
            if bad == good:
                continue
            bug = f"a {bad} b"
            fix = f"a {good} b"
            add(split, f"- {bug}\n+ {fix}", f"Corrige\nfn {name}(a: i32, b: i32) -> i32 {{ {bug} }}")
def add_unary_fixes():
    defs = [
        ("next", "n", "n + 1", "n - 1", "n + 1", "train"),
        ("twice", "n", "n + n", "n - n", "n + n", "train"),
        ("square", "x", "x * x", "x + x", "x * x", "train"),
        ("prev", "n", "n - 1", "n + 1", "n - 1", "val"),
        ("dec", "x", "x - 1", "x + 1", "x - 1", "val"),
        ("sub_two", "n", "n - 2", "n + 2", "n - 2", "test"),
    ]
    for name, param, good, bug, fixed, split in defs:
        add(
            split,
            f"- {bug}\n+ {fixed}",
            f"Corrige\nfn {name}({param}: i32) -> i32 {{ {bug} }}",
        )


def add_ternary_fixes():
    defs = [
        ("sum3", "a + b + c", "a - b + c", "a + b + c", "train"),
        ("sum3", "a + b + c", "a + b - c", "a + b + c", "train"),
        ("product3", "a * b * c", "a + b * c", "a * b * c", "train"),
        ("diff3", "a - b - c", "a - b + c", "a - b - c", "test"),
    ]
    for name, good, bug, fixed, split in defs:
        add(
            split,
            f"- {bug}\n+ {fixed}",
            f"Corrige\nfn {name}(a: i32, b: i32, c: i32) -> i32 {{ {bug} }}",
        )


DIALOGUE = {
    "salutations": (
        "train",
        ["salut", "salut !", "salut toi", "bonjour", "bonjour !", "bonsoir", "bonsoir !", "coucou", "hello", "hey", "salut à toi", "bonjour à toi", "salutations", "coucou toi"],
        ["Salut ! Comment puis-je t’aider ?", "Bonjour ! Que puis-je faire pour toi ?", "Salut ! Pose-moi une question courte.", "Bonjour, je t’écoute."],
    ),
    "etat": (
        "train",
        ["ça va ?", "ça va", "ça va bien ?", "comment ça va ?", "comment vas-tu ?", "tu vas bien ?", "comment tu vas ?", "la forme ?", "tu te sens bien ?", "tout va bien ?", "comment ça se passe ?", "ça roule ?"],
        ["Je vais bien, merci. Et toi ?", "Très bien, merci !", "Ça va, merci de demander.", "Je suis prêt à répondre."],
    ),
    "merci": (
        "train",
        ["merci", "merci beaucoup", "thanks", "je te remercie", "merci pour ta réponse", "merci bien", "super merci", "c’est gentil", "merci à toi", "mille mercis"],
        ["Avec plaisir !", "De rien.", "Je t’en prie.", "Content d’avoir aidé."],
    ),
    "depart": (
        "train",
        ["au revoir", "bye", "bye bye", "à plus", "à bientôt", "bonne nuit", "à demain", "salut bye", "je m’en vais", "bonne journée", "bonne soirée", "ciao"],
        ["Au revoir !", "À bientôt !", "Bonne journée !", "À la prochaine."],
    ),
    "identite": (
        "train",
        ["qui es-tu ?", "tu es qui ?", "comment tu t’appelles ?", "qu’est-ce que tu es ?", "tu es une ia ?", "tu es un robot ?", "c’est quoi ton nom ?", "présente-toi", "tu es quoi exactement ?", "tu es un humain ?", "tu es qui exactement ?", "tu peux te présenter ?"],
        ["Je suis Kitten, un petit assistant local.", "Je suis un petit modèle de langue qui tourne sur ce PC.", "Je m’appelle Kitten. Je suis une petite IA locale.", "Je suis un programme, pas un humain."],
    ),
    "capacites": (
        "train",
        ["que sais-tu faire ?", "tu peux faire quoi ?", "à quoi tu sers ?", "tu sais faire quoi ?", "quelles sont tes capacités ?", "tu peux m’aider avec quoi ?", "de quoi tu es capable ?", "tu fais quoi ?", "tu sers à quoi ?", "qu’est-ce que tu peux faire ?"],
        ["Je réponds à des questions courtes et j’aide sur de petits programmes Rust.", "Je peux discuter un peu et compléter de courtes fonctions Rust.", "Je suis expérimental. J’essaie de répondre court, mais je peux me tromper.", "Je fais de la discussion simple et un peu d’aide au code Rust."],
    ),
    "aide": (
        "train",
        ["aide-moi", "tu peux m’aider ?", "j’ai besoin d’aide", "peux-tu m’aider ?", "un coup de main ?", "je suis bloqué", "aide moi s’il te plaît", "tu peux m’expliquer ?", "j’ai une question", "viens m’aider"],
        ["Bien sûr. Dis-moi ce que tu veux faire.", "Oui, explique-moi ton problème simplement.", "Je t’écoute. Pose ta question.", "D’accord, dis-moi en une phrase."],
    ),
    "langue": (
        "train",
        ["tu parles français ?", "tu comprends le français ?", "parle-moi en français", "tu sais parler français ?", "tu réponds en français ?", "on peut parler français ?", "tu parles quelle langue ?", "tu es français ?", "tu comprends ce que je dis ?", "réponds en français"],
        ["Oui, je réponds en français.", "Je comprends des phrases simples en français.", "Je parle surtout français dans mes exemples.", "Oui, en français simple."],
    ),
    "code": (
        "train",
        ["tu sais écrire du code ?", "tu peux coder ?", "tu connais Rust ?", "tu sais faire du Rust ?", "tu peux corriger du code ?", "tu peux expliquer du code ?", "tu connais la programmation ?", "tu peux compléter une fonction ?", "tu sais lire du Rust ?", "tu fais du code ?"],
        ["Je complète de petites fonctions Rust.", "Un peu : je connais quelques exemples courts en Rust.", "Je peux corriger ou expliquer une petite fonction Rust.", "Je connais des exemples simples en Rust, pas les gros projets."],
    ),
    "limites": (
        "train",
        ["tu peux tout faire ?", "tu es très intelligent ?", "tu connais tout ?", "tu es infaillible ?", "tu as toujours raison ?", "tu sais tout faire ?", "tu es parfait ?", "tu peux tout répondre ?", "tu es fort ?", "tu es un expert ?"],
        ["Non, je suis petit et limité.", "Non, je me trompe souvent. Vérifie mes réponses.", "Je suis expérimental et je ne sais pas tout.", "Non, je n’ai pas de connaissances générales fiables."],
    ),
    "politesse": (
        "train",
        ["s’il te plaît", "sois bref", "réponds court", "fais court", "pas trop long", "en une phrase", "sois simple", "explique simplement", "rapidement", "sans détails"],
        ["D’accord.", "Compris, je vais faire court.", "Voici, en une phrase.", "Bien sûr."],
    ),
    "humeur": (
        "train",
        ["tu es content ?", "ça te plaît ?", "tu aimes parler ?", "tu es triste ?", "tu as des émotions ?", "tu ressens quelque chose ?", "tu es de bonne humeur ?", "tu t’ennuies ?", "tu es heureux ?", "tu as des sentiments ?"],
        ["Je n’ai pas d’humeur, mais je réponds volontiers.", "Je suis un programme, je n’ai pas de sentiments.", "Je n’ai pas d’émotions, je calcule des réponses."],
    ),
    "heure": (
        "val",
        ["quelle heure est-il ?", "tu connais l’heure ?", "il est quelle heure ?", "peux-tu me donner l’heure ?", "tu as l’heure ?", "c’est quelle heure ?", "dis-moi l’heure", "l’heure s’il te plaît", "tu sais quel jour on est ?", "on est quel jour ?"],
        ["Je ne connais pas l’heure. Regarde l’horloge de ton PC.", "Je n’ai pas accès à l’horloge.", "Je ne sais pas quel jour on est."],
    ),
    "meteo": (
        "val",
        ["il fait beau ?", "quel temps fait-il ?", "il pleut ?", "il fait froid ?", "tu connais la météo ?", "va-t-il pleuvoir ?", "il y a du soleil ?", "quelle température fait-il ?", "il fait chaud ?", "tu peux regarder dehors ?"],
        ["Je ne vois pas dehors.", "Je n’ai pas accès à la météo.", "Je ne connais pas le temps qu’il fait."],
    ),
    "blague": (
        "test",
        ["raconte une blague", "tu connais une blague ?", "fais-moi rire", "une blague s’il te plaît", "raconte-moi quelque chose de drôle", "tu as une blague ?", "dis une blague", "amuse-moi", "raconte une histoire drôle", "tu sais faire rire ?"],
        ["Je ne connais pas de blagues fiables.", "Je suis trop petit pour raconter des blagues.", "Je ne sais pas raconter de blagues."],
    ),
    "local": (
        "test",
        ["tu utilises internet ?", "tu es connecté ?", "tu es un service en ligne ?", "tu as accès au web ?", "tu cherches sur internet ?", "tu es dans le cloud ?", "tu fonctionnes en ligne ?", "tu dépends d’internet ?", "tu es hébergé où ?", "tu es sur un serveur ?"],
        ["Non, je tourne sur ce PC, sans connexion.", "Je fonctionne en local sur cette machine.", "Je n’ai pas accès à internet."],
    ),
}


def add_dialogue():
    for category, (split, prompts, replies) in DIALOGUE.items():
        n = len(replies)
        for i, prompt in enumerate(prompts):
            for k in range(4):
                add(split, replies[(i + k) % n], prompt)
    multi = [
        ("salut\nSalut ! Comment puis-je t’aider ?\nça va ?", "Je vais bien, merci. Et toi ?"),
        ("bonjour\nBonjour ! Que puis-je faire pour toi ?\nqui es-tu ?", "Je suis Kitten, un petit assistant local."),
        ("salut\nSalut ! Pose-moi une question courte.\nmerci", "Avec plaisir !"),
        ("bonjour\nBonjour, je t’écoute.\nque sais-tu faire ?", "Je peux discuter un peu et compléter de courtes fonctions Rust."),
    ]
    for prompt, reply in multi:
        add("train", reply, prompt)


def main():
    add_unary()
    add_binary()
    add_ternary()
    add_bool()
    add_loops()
    add_fixes()
    add_unary_fixes()
    add_ternary_fixes()
    add_dialogue()
    rng.shuffle(samples)
    OUT.write_text(
        "\n".join(json.dumps(s, ensure_ascii=False) for s in samples) + "\n",
        encoding="utf-8",
    )
    counts = {"train": 0, "validation": 0, "test": 0}
    for s in samples:
        counts[s["split"]] += 1
    print(f"{len(samples)} exemples écrits dans {OUT}")
    print(counts)


if __name__ == "__main__":
    main()
