"""Git output parser judge using the shared, verification-enabled shadow runner."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
# Override the archive pin in this private runner instance only.
sys.dont_write_bytecode = True
spec = spec_from_file_location('shadow_runner', here.parent / 'search/run.py')
runner = module_from_spec(spec)
spec.loader.exec_module(runner)
runner.PIN = 'a7f495457'
runner.run_suite(here, ['src/backend/git-history.ts'], 173, True)
