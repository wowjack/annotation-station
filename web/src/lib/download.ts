/** Hands a file to the browser to save, as if the user had clicked a link to it. */
export function download(file: { name: string; mime: string; bytes: Uint8Array }): void {
	const url = URL.createObjectURL(new Blob([file.bytes as BlobPart], { type: file.mime }));
	const link = document.createElement("a");
	link.href = url;
	link.download = file.name;
	link.click();
	// The browser may still be reading the blob; a minute is ample.
	setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
