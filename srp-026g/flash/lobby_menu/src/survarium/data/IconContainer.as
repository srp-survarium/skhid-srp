package survarium.data
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.IBitmapDrawable;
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
      
      protected var _icons:Array = new Array();
      
      private var _sheet:IBitmapDrawable;
      
      private var _iconW:uint;
      
      private var _iconH:uint;
      
      private var _stepH:uint;
      
      private var _stepV:uint;
      
      private var _vertical:Boolean;
      
      private var _atStart:Boolean;

      // Pixels from a cell's top to the icon's: an icon cut from the middle of a taller cell.
      private var _inset:uint;
      
      private var _count:uint;
      
      // A sheet's icons are cut out when first asked for: a sheet holds hundreds (the camouflage
      // ones 495 each), a lobby shows a few of them, and each cut icon is a texture of its own.
      public function IconContainer(name:String, iconW:uint, iconH:uint, sheet:IBitmapDrawable, vertical:Boolean = false, count:uint = 0, stepH:uint = 0, stepV:uint = 0, atStart:Boolean = true, inset:uint = 0)
      {
         _ids[name] = this;
         this._sheet = sheet;
         this._iconW = iconW;
         this._iconH = iconH;
         this._stepH = stepH;
         this._stepV = stepV;
         this._vertical = vertical;
         this._atStart = atStart;
         this._inset = inset;
         columns = Math.floor(Object(sheet).width / (iconW + stepH));
         rows = Math.floor(Object(sheet).height / (iconH + stepV));
         this._count = count ? Math.min(count,rows * columns) : rows * columns;
      }
      
      public static function getInstance(value:String) : IconContainer
      {
         return _ids[value];
      }
      
      public function getIcon(iconID:uint) : Icon
      {
         var bmp:Bitmap = new Bitmap(this.iconData(iconID),PixelSnapping.ALWAYS);
         bmp.smoothing = true;
         var icon:Icon = new Icon();
         icon.loadImage(bmp);
         return icon;
      }
      
      // An icon's own pixels (shared: draw from them, never change them).
      public function iconData(iconID:uint) : BitmapData
      {
         if(iconID >= this._count)
         {
            return null;
         }
         var icon:BitmapData = this._icons[iconID];
         if(icon == null)
         {
            var column:uint = this._vertical ? uint(iconID / this.rows) : iconID % this.columns;
            var row:uint = this._vertical ? iconID % this.rows : uint(iconID / this.columns);
            var offset:Matrix = new Matrix();
            offset.translate(-(this._iconW + this._stepH) * column - (this._atStart ? this._stepH : 0),-(this._iconH + this._stepV) * row - (this._atStart ? this._stepV : 0) - this._inset);
            icon = new BitmapData(this._iconW,this._iconH,true,0);
            icon.draw(this._sheet,offset,null,null,new Rectangle(0,0,this._iconW,this._iconH));
            this._icons[iconID] = icon;
         }
         return icon;
      }

      // {name, icon}: the container that cut these pixels and the icon's id there; null for other pixels.
      public static function locate(data:BitmapData) : Object
      {
         for(var name:String in _ids)
         {
            var icon:int = IconContainer(_ids[name])._icons.indexOf(data);
            if(icon >= 0)
            {
               return {name:name,icon:icon};
            }
         }
         return null;
      }

      public function toString() : String
      {
         return "[IconContainer]";
      }
   }
}

