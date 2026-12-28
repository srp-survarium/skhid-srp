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
      
      // the cells' pictures, each cut from the sheet when first asked for
      protected var _icons:Array = new Array();
      
      private var _cut:Function;
      
      public function IconContainer(name:String, iconW:uint, iconH:uint, iconBitmap:BitmapData, vertical:Boolean = false, count:uint = 0, stepH:uint = 0, stepV:uint = 0, atStart:Boolean = true)
      {
         _ids[name] = this;
         columns = Math.floor(iconBitmap.width / (iconW + stepH));
         rows = Math.floor(iconBitmap.height / (iconH + stepV));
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
         if(!this._icons[iconID])
         {
            this._icons[iconID] = this._cut(iconID);
         }
         var bmp:Bitmap = new Bitmap(this._icons[iconID],PixelSnapping.ALWAYS);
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

