pub struct NotificationPoller {
    ticks: u32,
}

impl NotificationPoller {
    /// Step number 0 of the polling loop.
    pub fn step_0(&mut self) -> u32 {
        self.ticks += 0;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 0;
        shifted
    }

    /// Step number 1 of the polling loop.
    pub fn step_1(&mut self) -> u32 {
        self.ticks += 1;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 1;
        shifted
    }

    /// Step number 2 of the polling loop.
    pub fn step_2(&mut self) -> u32 {
        self.ticks += 2;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 2;
        shifted
    }

    /// Step number 3 of the polling loop.
    pub fn step_3(&mut self) -> u32 {
        self.ticks += 3;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 3;
        shifted
    }

    /// Step number 4 of the polling loop.
    pub fn step_4(&mut self) -> u32 {
        self.ticks += 4;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 4;
        shifted
    }

    /// Step number 5 of the polling loop.
    pub fn step_5(&mut self) -> u32 {
        self.ticks += 5;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 5;
        shifted
    }

    /// Step number 6 of the polling loop.
    pub fn step_6(&mut self) -> u32 {
        self.ticks += 6;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 6;
        shifted
    }

    /// Step number 7 of the polling loop.
    pub fn step_7(&mut self) -> u32 {
        self.ticks += 7;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 7;
        shifted
    }

    /// Step number 8 of the polling loop.
    pub fn step_8(&mut self) -> u32 {
        self.ticks += 8;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 8;
        shifted
    }

    /// Step number 9 of the polling loop.
    pub fn step_9(&mut self) -> u32 {
        self.ticks += 9;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 9;
        shifted
    }

    /// Step number 10 of the polling loop.
    pub fn step_10(&mut self) -> u32 {
        self.ticks += 10;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 10;
        shifted
    }

    /// Step number 11 of the polling loop.
    pub fn step_11(&mut self) -> u32 {
        self.ticks += 11;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 11;
        shifted
    }

    /// Step number 12 of the polling loop.
    pub fn step_12(&mut self) -> u32 {
        self.ticks += 12;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 12;
        shifted
    }

    /// Step number 13 of the polling loop.
    pub fn step_13(&mut self) -> u32 {
        self.ticks += 13;
        let doubled = self.ticks * 2;
        let capped = doubled.min(1000);
        let shifted = capped + 13;
        shifted
    }

}
