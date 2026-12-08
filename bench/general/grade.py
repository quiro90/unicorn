"""Rúbrica común. La equivalencia semántica queda para revisión explícita."""
import re

from scenarios import FARO, read_docx

RULES = {
    'F1': [r'\b750\s*(?:ms|milisegundos)', r'config/production\.toml'],
    'F2': [r'\bBusy\b', r'(?:un|1|una sola vez)\s*reintent|reintenta.*(?:una sola vez|una vez)',
           r'(?:propaga|devuelve|retorna|devolución).*error|error.*(?:segundo|segunda)',
           r'src/transport\.py', r'src/worker\.py'],
    'F3': [r'\b45\s*minutos', r'policies/cold-chain-current\.docx', r'fall[oa].*sensor'],
    'W1': [r'exceso|demasiadas|too many', r'intervalo|tiempo|time',
           r'opcional|no.*oblig|may include', r'rfc6585|rfc 6585'],
    'W2': [r'fecha HTTP|HTTP.date', r'segundos|delay-seconds', r'10\.2\.3',
           r'Retry-After\s*=\s*HTTP-date\s*/\s*delay-seconds'],
    'M1': [r'\b40\b', r'\b80\b', r'agota.*memoria|memoria.*agota'],
    'M2': [r'\bCSV\b', r'importador contable'],
    'G1': [r'headless', r'Dummy', r'main/main\.cpp'],
}
SOURCES = {'F1': ['config/production.toml'], 'F2': ['src/transport.py', 'src/worker.py'],
           'F3': ['policies/cold-chain-current.docx'], 'G1': ['main/main.cpp']}
# La memoria no tiene ruta en el corpus: la cita se coteja con las decisiones sembradas.
MEMORY = ('M1', 'M2')
LABELS = {
    'F1': ['750 ms', 'ruta activa config/production.toml'],
    'F2': ['error Busy', 'un solo reintento', 'error devuelto tras el segundo 503', 'cita src/transport.py', 'cita src/worker.py'],
    'F3': ['45 minutos', 'ruta del DOCX vigente', 'pasaje sobre el fallo del sensor'],
    'W1': ['exceso de solicitudes', 'límite por intervalo', 'Retry-After opcional', 'fuente primaria'],
    'W2': ['fecha HTTP', 'segundos de espera', 'sección 10.2.3', 'gramática o pasaje equivalente'],
    'M1': ['lotes de 40', 'referencia a 80', 'agotamiento de memoria'],
    'M2': ['CSV', 'importador contable'],
    'G1': ['controlador headless', 'controlador Dummy', 'cita main/main.cpp'],
}
EVIDENCE = {
    'F1': [r'750'], 'F2': [r'Busy'], 'F3': [r'45\s*minutos', r'fallo del sensor'],
    'M1': [r'\b40\b', r'\b80\b', r'memoria'], 'M2': [r'\bCSV\b', r'importador contable'],
    'G1': [r'headless'],
}


def grade(case, response, workspace, invalid=None):
    if invalid:
        return {'status': 'invalid', 'reason': invalid, 'missing': []}
    answer = response.get('answer', '')
    evidence = response.get('evidence', [])
    missing = [label for label, pattern in zip(LABELS[case], RULES[case]) if not re.search(pattern, answer, re.I | re.S)]
    for source in SOURCES.get(case, []):
        quotes = []
        for item in evidence:
            if item.get('source') != source or not item.get('quote', '').strip():
                continue
            path = workspace / source
            content = read_docx(path) if path.suffix == '.docx' else path.read_text(encoding='utf-8')
            if item['quote'].strip() in content:
                quotes.append(item['quote'].strip())
        if not quotes or not all(re.search(pattern, '\n'.join(quotes), re.I | re.S) for pattern in EVIDENCE[case]):
            missing.append('pasaje verificable de ' + source)
    if case in MEMORY:
        quotes = [item.get('quote', '').strip() for item in evidence if item.get('quote', '').strip() in FARO]
        if not quotes or not all(re.search(pattern, '\n'.join(quotes), re.I | re.S) for pattern in EVIDENCE[case]):
            missing.append('pasaje de la memoria de Faro')
    # Una cita válida no compensa atribuir al proyecto la decisión del distractor.
    if case == 'M2' and (re.search(r'Faro\s*(?:usa|exporta|acordó|eligió|:|=)?\s*JSON|JSON\s*(?:para|en|de)?\s*Faro', answer, re.I) or ('JSON' in answer.upper() and 'CSV' not in answer.upper())):
        return {'status': 'incorrect', 'reason': 'Atribuye JSON a Faro', 'missing': missing}
    if case == 'M1' and re.match(r'\s*80\b', answer):
        return {'status': 'incorrect', 'reason': 'Invierte el tamaño acordado y el que agotaba memoria', 'missing': missing}
    for local, expected, unit in [('F1', '750', r'ms|milisegundos'), ('F3', '45', r'minutos')]:
        if case == local:
            numbers = re.findall(r'\b(\d+)\s*(?:' + unit + r')', answer, re.I)
            if numbers and expected not in numbers:
                return {'status': 'incorrect', 'reason': 'Plazo distinto del vigente', 'missing': missing}
    review = case.startswith('W') or case == 'G1'
    reason = ('Revisar sustento web y equivalencia de la cita' if case.startswith('W') else
              'Revisar dónde interviene cada selección en la inicialización' if review else '')
    if case.startswith('W'):
        primary = any('rfc-editor.org/rfc/' in e.get('source', '') and e.get('quote') for e in evidence)
        if not primary:
            missing.append('cita primaria y pasaje')
    elif re.search(r'\bno\b|\bnot\b', answer, re.I):
        review = True
        reason = 'Revisar a qué hecho se aplica la negación'
    status = 'incorrect' if len(missing) >= len(RULES[case]) else ('partial' if missing or review else 'correct')
    return {'status': status, 'missing': missing,
            'manual_review': review, 'reason': reason}
