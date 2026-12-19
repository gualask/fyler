interface Props {
    src: string;
    alt: string;
    className?: string;
    imageRotation: number;
}

/** A thumbnail that turns when its rotation changes; the first paint is not animated. */
export function RotatedThumbnailImage({ src, alt, className, imageRotation }: Props) {
    return (
        <img
            src={src}
            alt={alt}
            className={className}
            style={{
                transform: `rotate(${imageRotation}deg)`,
                transition: 'transform 0.3s ease-in-out',
            }}
        />
    );
}
