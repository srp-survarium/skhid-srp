package survarium.tiled
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   
   public class TileParser
   {
      
      internal static var _tilesV:Vector.<Bitmap> = new Vector.<Bitmap>();
      
      internal static var _tiles:Object = new Object();
      
      internal static var _tilesA:Array = new Array();
      
      public function TileParser()
      {
         super();
      }
      
      public static function getTile(param1:String) : Bitmap
      {
         return new Bitmap(_tiles[param1]);
      }
      
      public static function getBitmap(param1:String) : BitmapData
      {
         return _tiles[param1];
      }
      
      public static function forTile(param1:Function) : void
      {
         var _loc2_:* = undefined;
         for each(_loc2_ in _tilesA)
         {
            param1(new Bitmap(_loc2_));
         }
      }
      
      public static function parse(param1:Class, param2:Array) : void
      {
         var _loc10_:Object = null;
         var _loc11_:String = null;
         var _loc12_:BitmapData = null;
         var _loc3_:BitmapData = new param1();
         var _loc4_:Matrix = new Matrix();
         var _loc5_:int = 0;
         var _loc6_:int = 0;
         var _loc7_:int = 0;
         var _loc8_:int = 0;
         var _loc9_:int = 0;
         while(_loc9_ < param2.length)
         {
            _loc10_ = param2[_loc9_];
            _loc11_ = _loc10_.name;
            _loc8_ = int(_loc10_.w);
            _loc7_ = int(_loc10_.h);
            if(_loc10_.x != undefined)
            {
               _loc4_.tx = -_loc10_.x;
               _loc4_.ty = -_loc10_.y;
            }
            _loc12_ = new BitmapData(_loc8_,_loc7_,true,0);
            _loc12_.draw(_loc3_,_loc4_,null,null,new Rectangle(0,0,_loc8_,_loc7_));
            _loc4_.translate(-_loc8_,0);
            _tiles[_loc11_] = _loc12_;
            _tilesA.push(_loc12_);
            _loc9_++;
         }
      }
   }
}

