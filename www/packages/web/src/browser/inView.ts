export function whenNear(element: Element, margin = "0px") {
	return new Promise<void>((resolve) => {
		const watcher = new IntersectionObserver(
			(entries) => {
				if (!entries.some((entry) => entry.isIntersecting)) return;
				watcher.disconnect();
				resolve();
			},
			{ rootMargin: margin },
		);
		watcher.observe(element);
	});
}
