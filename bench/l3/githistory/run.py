"""Git output parser judge using the shared, verification-enabled shadow runner."""
from pathlib import Path
import runpy

here = Path(__file__).resolve().parent
runpy.run_path(str(here.parent / 'search/run.py'))['run_suite'](
    here, ['src/backend/git-history.ts'], 171, True)
