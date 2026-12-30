using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Storage;
using Windows.Storage.Streams;

namespace Dayplify;

public sealed partial class MainWindow
{
    private const int ThumbnailPixels = 36;
    private const int PreviewMaxSize = 320;
    private static readonly SemaphoreSlim PictureDecoders = new(2);

    private static async Task<BitmapImage?> DecodePicture(string path, int width, int height)
    {
        await PictureDecoders.WaitAsync();
        try
        {
            using var stream = await FileRandomAccessStream.OpenAsync(path, FileAccessMode.Read);
            var source = new BitmapImage
            {
                AutoPlay = false,
                DecodePixelWidth = width,
                DecodePixelHeight = height
            };
            await source.SetSourceAsync(stream);
            return source.PixelWidth > 0 && source.PixelHeight > 0 ? source : null;
        }
        catch (Exception)
        {
            // Cache eviction, invalid data and unsupported codecs leave the file action available.
            return null;
        }
        finally { PictureDecoders.Release(); }
    }

    private void FileIconLoaded(object sender, RoutedEventArgs e) => LoadFileIcon((Grid)sender);

    private void FileIconContextChanged(FrameworkElement sender, DataContextChangedEventArgs e)
    {
        if (sender.IsLoaded) LoadFileIcon((Grid)sender);
    }

    private void FileIconUnloaded(object sender, RoutedEventArgs e)
    {
        var tile = (Grid)sender;
        tile.Tag = null;
        ClearFileIcon(tile);
    }

    private static void ClearFileIcon(Grid tile)
    {
        if (ToolTipService.GetToolTip(tile) is ToolTip tip)
        {
            tip.IsOpen = false;
            ToolTipService.SetToolTip(tile, null);
        }
        FindChild<Image>(tile)!.Source = null;
        FindChild<Border>(tile, "PictureTile")!.Visibility = Visibility.Collapsed;
        FindChild<FontIcon>(tile)!.Visibility = Visibility.Visible;
    }

    private static async void LoadFileIcon(Grid tile)
    {
        // Loaded and DataContextChanged can both fire for the same container.
        // Do not replace a tooltip while it is being opened for that row.
        if (ReferenceEquals(tile.Tag, tile.DataContext)) return;
        tile.Tag = tile.DataContext;
        ClearFileIcon(tile);
        if (tile.DataContext is not FileRow { LocalPath: string path, IsPicture: true } row) return;
        // FileAttachmentEntry sets both decode dimensions on its BitmapImage.
        var thumb = await DecodePicture(path, ThumbnailPixels, ThumbnailPixels);
        if (thumb == null || !tile.IsLoaded || !ReferenceEquals(tile.Tag, row)) return;
        var width = thumb.PixelWidth;
        var height = thumb.PixelHeight;
        FindChild<Image>(tile)!.Source = thumb;
        FindChild<Border>(tile, "PictureTile")!.Visibility = Visibility.Visible;
        FindChild<FontIcon>(tile)!.Visibility = Visibility.Collapsed;

        // Reserve the final aspect ratio before WinUI positions the tooltip.
        var scale = Math.Min(1d, (double)PreviewMaxSize / Math.Max(width, height));
        var preview = new Image
        {
            Stretch = Stretch.Uniform, Source = thumb,
            Width = Math.Max(1, width * scale), Height = Math.Max(1, height * scale)
        };
        var tip = new ToolTip
        {
            Content = preview, Padding = new Thickness(0), BorderThickness = new Thickness(1),
            MaxWidth = PreviewMaxSize + 2, MaxHeight = PreviewMaxSize + 2
        };
        tip.Opened += async (sender, _) =>
        {
            var popup = (ToolTip)sender;
            var rasterScale = Math.Min(1d, scale * popup.XamlRoot.RasterizationScale);
            var large = await DecodePicture(path, (int)Math.Ceiling(width * rasterScale), (int)Math.Ceiling(height * rasterScale));
            if (large != null && popup.IsOpen) ((Image)popup.Content).Source = large;
        };
        tip.Closed += (sender, _) => ((Image)((ToolTip)sender).Content).Source = thumb;
        ToolTipService.SetToolTip(tile, tip);
    }
}
