package survarium.data
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.PixelSnapping;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   import flash.utils.Dictionary;
   import survarium.core.Icon;
   
   public class IconContainer
   {
      
      protected static var _ids:Dictionary = new Dictionary();
      
      public var rows:uint = 0;
      
      public var columns:uint = 0;
      
      // Reserve all cells, but cut a texture only when first asked for.
      private var _icons:Vector.<BitmapData>;
      
      private var _cut:Function;
      
      public function IconContainer(name:String, iconW:uint, iconH:uint, iconBitmap:BitmapData, vertical:Boolean = false, count:uint = 0, stepH:uint = 0, stepV:uint = 0, atStart:Boolean = true)
      {
         _ids[name] = this;
         columns = Math.floor(iconBitmap.width / (iconW + stepH));
         rows = Math.floor(iconBitmap.height / (iconH + stepV));
         this._icons = new Vector.<BitmapData>(count ? Math.min(count,rows * columns) : rows * columns,true);
         this._cut = function(id:uint):BitmapData
         {
            var c:int = vertical ? int(id / rows) : id % columns;
            var r:int = vertical ? id % rows : int(id / columns);
            var iconBmpData:BitmapData = new BitmapData(iconW,iconH,true,0);
            var mat:Matrix = new Matrix();
            if(atStart)
            {
               mat.translate(-(iconW + stepH) * c - stepH,-(iconH + stepV) * r - stepV);
            }
            else
            {
               mat.translate(-(iconW + stepH) * c,-(iconH + stepV) * r);
            }
            iconBmpData.draw(iconBitmap,mat,null,null,new Rectangle(0,0,iconW,iconH));
            return iconBmpData;
         };
      }
      
      public static function getInstance(value:String) : IconContainer
      {
         return _ids[value];
      }
      
      public function getIcon(iconID:uint) : Icon
      {
         // A quick slot with no mapped icon passes indexOf's -1 as uint.MAX_VALUE.
         // In Scaleform writing this index sets the array length to zero, losing
         // every custom cell. A missing icon must never be cut or cached.
         var data:BitmapData = null;
         if(iconID < this._icons.length)
         {
            data = this._icons[iconID];
            if(data == null)
            {
               data = this._cut(iconID);
               this._icons[iconID] = data;
            }
         }
         var bmp:Bitmap = new Bitmap(data,PixelSnapping.ALWAYS);
         bmp.smoothing = true;
         var icon:Icon = new Icon();
         icon.loadImage(bmp);
         return icon;
      }
      
      // A cell's icon in place of the atlas's (a free cell's): a bitmap of the cell's size.
      public function setIcon(iconID:uint, bitmapData:BitmapData) : void
      {
         this._icons[iconID] = bitmapData;
      }

      public function toString() : String
      {
         return "[IconContainer]";
      }
   }
}

