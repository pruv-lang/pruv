        pub(super) fn terminal(&self) -> bool { self.terminal }
        // the handles (input, output) a Loop slot reads and writes; the terminal stays here for resize and the end
        pub(super) fn lend(&mut self) -> io::Result<(Option<File>, Option<File>)> {
            #[cfg(unix)]
            return Ok((self.input.take(), self.out.as_ref().map(File::try_clone).transpose()?));
            #[cfg(windows)]
            {
                let input = match self.input.take() {
                    Some(platform::Input::Direct(f)) => Some(f),
                    Some(platform::Input::Closed) | None => None,
                    queued => { self.input = queued; return Err(ErrorKind::Unsupported.into()); }
                };
                Ok((input, self.out.take()))
            }
        }
        pub(super) fn hang_up(&mut self) { self.input = None; self.out = None; }
